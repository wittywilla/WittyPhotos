# The Rust port

WittyPhotos was a Go program (module API 6). It is now a Rust module on module API 7 (`witty.json`, `api.json`, `settings.json`). This file says what became what, which tests prove which behaviour, and what the Host API could not do.

Two crates: `crates/witty-photo-meta` (EXIF, picture sizes and RAW previews from bytes, no dependencies, no decoding) and `crates/wittyphotos` (the module: albums, the map, the six SDUI sources and six commands, scan describe and identify).

## Files

`witty.json` is the only manifest and holds the version (`package.json`, `Cargo.toml` and the changelog follow it through `witty bump`). `module.json`, `integration.json`, `sdui.json`, `kit/web` and `web/app/register.tsx` are gone. The pages are two module API 7 web views (`views.timeline`, `views.map` in `witty.json`) built by `npm run build` into `web/dist/<view>/` (esbuild, `scripts/build.mjs`); the apps that cannot draw web views and the library takeover come from `screens.json`, checked by `witty screens check --strict`. A view holds no token: it asks the module's own routes through the view bridge (`web/witty.js`, a copy of the SDK's `sdk/ts/bridge.js`) and takes picture addresses from `witty.image`.

## Names: Go to Rust

| Go | Rust |
|---|---|
| `exif.go` `ReadFile`, `Parse` | `witty_photo_meta::read_file`, `parse` (`exif.rs`) |
| `exif.go` `Info`, `Taken` | `witty_photo_meta::Info`, `Taken` |
| `exif.go` `IsRaw`, `rawExts` | `is_raw`, `RAW_EXTENSIONS` |
| `exif.go` `headLimit`, `maxTags`, `maxTagText`, `maxTagList` | `HEAD_LIMIT`, `tiff.rs` bounds |
| `dims.go` `Dimensions`, `webpSize`, `bmpSize` | `dimensions`, `dimensions_file` (`dims.rs`) |
| `preview.go` `RawPreview` | `raw_preview_file`, `plan_preview`, `preview_range` (`preview.rs`) |
| `api/calls.go` helper calls `read`, `dimensions`, `preview` | `GET /exif`, scan `describe` (fields and size), `GET /preview` (`scan.rs`, `routes.rs`); error codes `bad-call`, `no-preview`, `no-exif` kept (`Error::code`, `Fail`) |
| `api/albums.go` handlers (`handleList`, `handleCreate`, `handleUpdate`, `handleDelete`, items handlers) | `albums.rs` `Albums::{list, create, update, delete, items, add, remove}`; routes in `routes.rs` |
| `api/mapsettings.go` | `map.rs` `valid_map_tiles`, `valid_map_credit`, `online_map`; `settings.json` |
| `api/sdui.go` sources | `sources.rs` `answer` (`wittyphotos.albums`, `wittyphotos.album`) |
| `api/lifecycle.go` `Watch`, `Heard`, `Lifecycle` | `state.rs` `State::{heard, forget_gone, uninstall, quiesce, restore, flush}`; wired in `main.rs` |
| `api/api.go` `Routes` | `routes.rs` `router`, `ROUTES` |
| `store/store.go` | `store.rs` `Db` (rusqlite, same tables, columns and `wittyphotos.db`) |
| `module.go` `ManifestJSON` | `witty.json` |
| `cmd/wittyphotos-module/main.go` | `main.rs` |
| `ui/ui.go` | `screens.json` (static; the Go kit's golden check has no Rust equivalent, `witty screens check` and `scripts/test-web.mjs` take its place) |
| `web/app/PhotosLibrary.tsx`, `PhotoViewer.tsx`, `register.tsx`, `paths.ts` | `web/app/Library.tsx`, `Albums.tsx`, `Viewer.tsx`, `Pic.tsx`, `Shell.tsx`, `timeline.tsx`, `map.tsx`, `api.ts`, `bridge.ts` |
| the server's `/api/photos/...` routes the old pages called (list, months, folders, map, favourites, detail) | `pages.rs` and `photos.rs`, routes `listLibraries`, `listMonths`, `listPhotos`, `listFolders`, `listPlaces`, `getPhoto`, `setFavorite`, `getScan`, `startScan`, `getMap`, `setMapOutline`, `getMe` (`routes.rs`, `api.json`) |

## Tests: Go to Rust (28 Go; 54 Rust in two crates, 30 in `npm test`)

| Go test | Rust test |
|---|---|
| `TestParseEXIF` | `witty-photo-meta` `tests::parse_exif` |
| `TestContainers` | `tests::containers` |
| `TestMalformed` | `tests::malformed` |
| `TestRawPreview` | `tests::raw_preview` |
| `TestDimensions` | `tests::dimensions` |
| `FuzzParse` | `tests::fuzz_parse` (fixed mutations of every sample, no fuzzing engine) |
| `TestTagsClaimingHugeValuesCostLittle` | `tests::tags_claiming_huge_values_cost_little` |
| `TestRAFPointingAtItself` | `tests::raf_pointing_at_itself` |
| `TestManifestListsRawExtensions` | `wittyphotos` `tests::manifest_lists_raw_extensions` (and `witty-photo-meta` `tests::raw_extensions_are_the_25_of_the_manifest`) |
| `TestCalls` | `witty-photo-meta` `tests::calls`; `wittyphotos` `tests::exif_and_preview_keep_their_errors` |
| `TestNobodySignedIn` | `tests::nobody_signed_in` |
| `TestAlbumsMadeAndSeen` | `tests::albums_made_and_seen` |
| `TestNamesAndLimits` | `tests::names_and_limits` |
| `TestKidsAndGuestsOnlyLook` | `tests::kids_and_guests_only_look` |
| `TestOwnerOrAdminChanges` | `tests::owner_or_admin_changes` |
| `TestItemsVisibleOnly` | `tests::items_visible_only` |
| `TestNewestFirstAndCovers` | `tests::newest_first_and_covers` |
| `TestAlbumsHoldingAnItem` | `tests::albums_holding_an_item` |
| `TestMap` | `tests::map` |
| `TestValidMapTiles` | `tests::valid_map_addresses_and_credit` |
| `TestEventsForget` | `tests::events_forget` |
| `TestUninstall` | `tests::uninstall` |
| `TestSources` | `tests::sources` |
| `TestIntegrationRoutes` | `tests::integration_routes` (now api.json against `ROUTES`) |
| `TestStore` | `store::tests::store` |
| `TestSDUIFile` | `scripts/test-web.mjs` "screens.json takes the views by name" and `witty screens check --strict` |
| `TestServerReadsIt` | `scripts/test-web.mjs` (views and pages) and `scripts/browser.mjs` (the pages in a browser) |
| `TestIntegrationFile` | none: there is no `integration.json`; `witty check --strict` reads `witty.json` |

New tests with no Go twin: `scan::tests::stems`, `tests::identify_claims_raw_files`, `tests::describe_gives_what_the_server_keeps`, `tests::bodies_over_the_limit_are_refused`, `tests::who_is_asking`, `tests::manifest_matches_the_program`, `tests::clocks_and_months`, `tests::entries_read_what_the_server_says`, `tests::timeline_months_and_pages`, `tests::me`, `tests::libraries_search_and_folders`, `tests::favourites`, `tests::photo_details`, `tests::map_groups`, `tests::scan_from_the_page`, `tests::map_outline_choice`, `tests::the_maps_server_is_a_setting`, `tests::pages_change_only_what_the_person_may`; for the pages `scripts/test-web.mjs`, `web/app/format.test.mjs`, `web/app/photoUrls.test.mjs`, `web/app/mapMath.test.mjs` and `scripts/browser.mjs`; `tests::dates_come_from_file_names`, `tests::entries_read_dates_and_live_photos`, `tests::describe_reads_headers_only`, `tests::exif_date_beats_the_name`, `web/app/slideshow.test.mjs`, `tests::problems_are_problem_json`, `witty-photo-meta` `tests::header_checks_hold`, `tests::original_is_passed_on_and_capped`, `web/app/original.test.mjs`.

Routes are exercised through the same functions the router calls (`routes::do_*`), over an in-memory stand-in for the Host API. `witty test` additionally runs the real process and checks every route against `api.json`.

## The SDK at `86125d3`

`crates/wittyphotos/Cargo.toml` pins `witty` by `rev = "86125d3c35e99d0511fd0cd207973772d66d908d"` (it was the branch). What changed for this module:

- `getItem` and `readItemFile` take their parameter structs (`GetItemParams`, `ReadItemFileParams`); `Item.pictures` holds picture ids, and a card's image is `images.poster.url = /api/v2/pictures/<id>` with no size (`sources.rs`, from the item's `pictures.poster`); `Person.limited`; `Identified.files`; `ItemFile.path`.
- The bridge (`web/witty.js`, a copy of the SDK's `sdk/ts/bridge.js`): image kinds `poster | backdrop | logo | thumbnail | motion` (`photoUrls.ts` used `primary` and `thumb`); `play({ item })` (the page passed a bare id); `navigate({ view | page, params })` (it passed `{ item }` and `{ library }`); `back` handlers answer `true` when they handled it; `save`, `cast`.
- Module routes are served under `/api/v2/modules/wittyphotos/`; `witty::web::Json` and `Query` are the SDK's strict ones (the module reads bodies as bytes and `Query` as pairs, as before).
- Not changed in the module: the SDK's made-up host numbers items, the module already read numbers.

`witty test` on the PC (Linux, the low-end profile): main process 2.3 MB idle, 3.4 MB at most, of 32 MB; 0 ms of CPU to start; 0.00% of a core idle.

## Parity rows

"Full" means a Rust test checks the behaviour the row names. "Partly" says what is not proven.

| Row | State | Rust tests |
|---|---|---|
| PHO-001 | full | `albums_made_and_seen`, `albums_holding_an_item`, `nobody_signed_in` |
| PHO-002 | full, with a change: the body limit is 16 KB, not 1 MB | `names_and_limits`, `kids_and_guests_only_look`, `bodies_over_the_limit_are_refused` |
| PHO-003 | full | `newest_first_and_covers`, `owner_or_admin_changes`, `bodies_over_the_limit_are_refused` |
| PHO-004 | full | `owner_or_admin_changes` |
| PHO-005 | full | `items_visible_only`, `owner_or_admin_changes` |
| PHO-006 | full | `items_visible_only`, `bodies_over_the_limit_are_refused` |
| PHO-007 | full | `items_visible_only` |
| PHO-008 | full, with a change: an administrator names the map's own server (`mapServer`) and the path of its squares (`mapSquares`); the map view may load pictures from that server and no other (`views.map.imageSettings`). `/map` answers the joined address | `map`, `the_maps_server_is_a_setting`, `integration_routes` |
| PHO-009 | full for the checks: `mapServer` must be an https internet name (a setting of format `uri`, the rule the host has for a view's picture hosts), `mapSquares` a path with {z}, {x} and {y}; one that fails gives no online map | `map`, `valid_map_addresses_and_credit`, `the_maps_server_is_a_setting` |
| PHO-010 | partly: the map's settings are in `settings.json` and grouped with `x-witty-group` ("Online map" for the server's three, "Your map" for the person's `mapOutline`, `x-witty-scope: person`); the host draws the form. The SDK at `ac2013e` has no `showIf`, `patternHint` or url input for module settings, so the address and credit show while the online map is off and the field is plain text; no test draws the form | `map_outline_choice`, `scripts/test-web.mjs` (groups) |
| PHO-011 | full | `sources` |
| PHO-012 | full | `sources` |
| PHO-013 | partly: the `recentlyAdded` source is the app's, used as the fallback grid of each view and by the preset; `witty screens check` proves the file, no test draws it | `scripts/test-web.mjs` (screens), `witty screens check --strict` |
| PHO-014 | built, untested in an app: eight pages in `screens.json` (the library, Photos, albums, one album, the album forms for a new and a kept one, the map, and the administrators' page). Photos lists "Maps and albums", one row for each library the person may open (`wittyphotos.places`), and the person's favourites | `sources`, `pages_change_only_what_the_person_may`, `scripts/test-web.mjs` (screens) |
| PHO-015 | full for the declaration and the page; partly for the pictures: the views run in a browser against a made-up host | `scripts/test-web.mjs` (views), `scripts/browser.mjs` |
| PHO-016 | full: the Photos entry, and an administrators' entry for the Photo libraries page | `scripts/test-web.mjs` (screens) |
| PHO-017 | full | `scripts/test-web.mjs` (screens) |
| PHO-018 | built, untested: the tab, the open album or folder and the search are the view's params, which the page changes with `witty.navigate({ view, params })` (`address.ts`), so a reload and Back return to them. An app that doesn't reopen the page leaves it to go there by itself | `address.test.mjs`, `scripts/browser.mjs` |
| PHO-019 | full for the data and the wording; the grid is checked in a browser | `clocks_and_months`, `timeline_months_and_pages`, `format.test.mjs`, `scripts/browser.mjs` |
| PHO-020 | full for the search; the box is not driven in a browser | `libraries_search_and_folders` |
| PHO-021 | full for the data; the heart is not driven in a browser | `favourites`, `scripts/browser.mjs` (the favourites tab) |
| PHO-022 | built, untested in an app: the albums and one album are pages every app draws, with New album, Edit, Delete, Use as cover and Remove from album for those who may, and the same in the web view. Sharing with a person is the app's ("Open in the app") | `albums_made_and_seen`, `owner_or_admin_changes`, `pages_change_only_what_the_person_may`, `scripts/browser.mjs` |
| PHO-023 | built, untested in an app: the form is a page every app draws (`wittyphotos-album-new`, `wittyphotos-album-edit`) and a dialog in the web view; both are held to the same limits (name 200, description 4000, shared) | `names_and_limits`, `pages_change_only_what_the_person_may` |
| PHO-024 | partly: adding and removing pictures is proven; the selection bar and the dialog are not driven in a browser | `items_visible_only`, `owner_or_admin_changes` |
| PHO-025 | full for the data; shown in a browser | `libraries_search_and_folders`, `scripts/browser.mjs` |
| PHO-026 | full: marked Planned, looks at no picture | `scripts/browser.mjs` |
| PHO-027 | built, untested: Scan in the view (administrators only) starts a scan and says how many files it has looked at, of how many once the host has counted, and how many pictures it found; the page fills again when it is done | `scan_from_the_page`, `address.test.mjs` (the words) |
| PHO-028 | partly: next, Escape and the details open in a browser; zoom, pan, swipe, wheel and the rest of the keys are not driven; the app's Back closes the viewer first and the page answers it (`witty.on('back')` returns true when it handled it) | `scripts/browser.mjs` |
| PHO-029 | full: 2, 3, 5, 8 and 15 seconds, 5 by default, the next picture wraps at the end and skips clips; the rules are `web/app/slideshow.ts`; the browser check starts one at 2 s, sees it step on and stop | `slideshow.test.mjs` (choices, default, order), `scripts/browser.mjs` |
| PHO-030 | full: a picture with a clip beside it (a second file ending `.mov`, `.mp4` or `.m4v`) is `live` in its details; the viewer asks the bridge for the clip (`witty.image(item, { kind: 'motion' })`) and shows a Live button when it answers with an address, and hides it when the host answers WM4008 (no clip). The clip plays inline, muted and looping, on the picture, on press and hold (350 ms) or hover (600 ms) of the picture, and while the Live button is held (a short press or the keyboard toggles it); a clip that won't load is asked for again once, as the address lasts ten minutes. The app's player (`witty.play`) is not involved. The clip is not found by the module's scan, the server pairs it (see Gaps) | `entries_read_dates_and_live_photos`, `slideshow.test.mjs` (when it is live, the plan, the address and the no-clip answer, hold and hover), `scripts/browser.mjs` (holding the Live button starts a muted, looping `<video>` from the bridge's address and letting go stops it) |
| PHO-031 | full for the data, with a change: a favourite is the module's own, not a server reaction; the old reactions are not imported | `favourites` |
| PHO-032 | partly: add to album is built and driven in a browser from the viewer; Show on another device asks the bridge's `cast` (driven in the browser check); Share has no bridge call and is "Open in the app" (`witty.navigate({ page: 'detail', params: { item } })`; the page id is unconfirmed against a real app) | `scripts/browser.mjs`, `items_visible_only`, `owner_or_admin_changes` |
| PHO-033 | full: the details, and Save original: a module route (`getOriginal`, `GET /photos/{id}/original`) streams the first file, never held whole, and the page hands it to the bridge's `witty.save`; a file over 64 MB (the most `save` takes) is refused with 413 `too-large` before any of it is read, and the page says so without asking | `photo_details`, `original_is_passed_on_and_capped`, `original.test.mjs`, `scripts/browser.mjs` |
| PHO-034 | full for the maths and the grouping; shown in a browser | `map_groups`, `mapMath.test.mjs`, `scripts/browser.mjs` |
| PHO-035 | full for the choice (now a person's setting) and the hosts; the broken-tiles notice is built and not tested; the browser check draws the outline only | `map_outline_choice`, `the_maps_server_is_a_setting`, `mapMath.test.mjs`, `scripts/browser.mjs` |
| PHO-036 | full (kinds `poster` and `thumbnail`, the bridge's picture names) | `photoUrls.test.mjs` |
| PHO-037 | full | `scripts/test-web.mjs` (views), `scripts/browser.mjs` |
| PHO-038 | full for the file; the takeover itself is the app's | `scripts/test-web.mjs` (screens), `witty screens check --strict` |
| PHO-039 | full | `parse_exif`, `containers`, `describe_gives_what_the_server_keeps` |
| PHO-040 | full | `dimensions` |
| PHO-041 | full | `raw_preview`, `exif_and_preview_keep_their_errors` |
| PHO-042 | full | `raw_extensions_are_the_25_of_the_manifest`, `manifest_lists_raw_extensions`, `identify_claims_raw_files` |
| PHO-043 | partly: now `/exif`, `/preview` and scan describe; no helper process | `calls`, `exif_and_preview_keep_their_errors` |
| PHO-044 | full: the module's own schema, no import of the Go version's data | `store::tests::store` |
| PHO-045 | full | `albums_made_and_seen`, `items_visible_only`, `owner_or_admin_changes` |
| PHO-046 | full | `kids_and_guests_only_look`, `albums_made_and_seen` (limited account), `who_is_asking` |
| PHO-047 | full: `user.deleted` forgets the account's albums and favourites, and `library.removed` (subscribed with `wake`) forgets those of the photo library an administrator removed; a library of another kind, or an event with no library, forgets nothing. The module no longer compares libraries at a scan's end | `events_forget` |
| PHO-048 | full | `uninstall` |
| PHO-049 | partly: `witty test` starts the real process and checks it; no Rust test starts it | `witty test` (not a cargo test) |
| PHO-050 | full for the routes (`api.json` against `ROUTES`, and `witty test` against the process) | `integration_routes` |
| PHO-051 | full | `manifest_matches_the_program`, `witty check --strict` |
| PHO-052 | partly: builds are checked on the host system only (Windows and Linux cross builds of the module need a C cross compiler; `witty-photo-meta` is checked for both) | none |
| PHO-053 | full | `malformed`, `tags_claiming_huge_values_cost_little`, `raf_pointing_at_itself`, `fuzz_parse`, `header_checks_hold` |

Rows with other prefixes:

| Row | State | Rust tests |
|---|---|---|
| LAY-161 | full for the declaration: the photo timeline and photo map are the module views `wittyphotos.timeline` and `wittyphotos.map` (`views.timeline`, `views.map`), placed by `screens.json`; drawn in a browser | `scripts/test-web.mjs` (screens, views), `witty screens check --strict` (the screens program), `scripts/browser.mjs` |
| LIB-095 | full: the scan reads headers only (EXIF and picture size from the first 4 MB, RAW from the first 8 MB, never the whole file), no decoding, no FFmpeg; a RAW claims its stem so it groups with the JPEG beside it; thumbnails are the server's, made when asked | `describe_reads_headers_only` (a 4 GB file is read up to 4 MB), `describe_gives_what_the_server_keeps`, `identify_claims_raw_files`, `witty-photo-meta` `tests::containers`, `dimensions`, `raw_preview` |
| LIB-096 | full for dates and the map's groups: the Go server read a date from a file name (`DateFromName`) and grouped pictures for the map (`PhotoClusters`); the module now dates a picture that has no EXIF date by its name (`names.rs`, in the scan's describe and in what it reads of the server's items), and groups the map in `Catalogue::groups` (PHO-034). Time clusters were never in the Go code. The scan itself, the pairing of a RAW with its JPEG and of a clip with its picture (`pairPhotos`), is the server's | `dates_come_from_file_names`, `describe_reads_headers_only`, `exif_date_beats_the_name`, `entries_read_dates_and_live_photos`, `map_groups`, `a_big_library_fits_the_memory_budget` |
| WEB-428 | not this module's: the kinds in the server's library settings page (the server's web app); the module only declares the `photos` kind | none |
| WEB-494 | not this module's: the "Sharing" page of the server's settings (a disabled switch, shown as planned); the module has no setting for it | none |

## Gaps

What the Host API could not answer, and what was done instead.

- **Pictures are checked by `ids`.** The Host API filters `listItems` by `ids` (at most 500); the module uses it. `library.removed` is used for forgetting a removed library's albums (PHO-047).
- **Ids are text.** Library and picture ids are kept, sent and compared as the host writes them, so a host that names pictures by folder and file (the module as an app of its own) works like a server that numbers them. Album ids are the module's own numbers.
- **A view reaches only the module's routes.** It holds no token and cannot call the server's photo API, so the module reads each library through the Host API (page by page, at most 200000 pictures a library, kept 30 s per person) and serves the months, pages, folders, places and details itself.
- **A view cannot load pictures itself.** Addresses come from `witty.image` (at most 10 minutes; the page asks again once on a failure). RAW thumbnails therefore depend on the server's own picture pipeline, not on `/preview`.
- **The server's scan must put a live photo's clip into its one item.** It did, in Go, by name. `Identified.files` now lets a claim name files beside it (matched by name, ASCII-case-insensitively), but the module claims only RAW files; claiming every JPEG and HEIC to attach a clip would make it the owner of every ordinary photo, and nothing in the SDK says what the host then does with such a picture (thumbnails, pairing), so it is not done (LIB-152 stays the server's). The viewer plays the clip through the bridge's `image` kind `motion`, which answers the address of the clip or the problem WM4008 when the item has none.
- **Not in the pages:** upload from the page (the Host API has no call that adds a file to a library), the share dialog (no bridge call; "Open in the app" instead), steering the viewer from a remote (the bridge's `control` goes only to the active player of an `extends.players` entry, and a photo viewer is none) and the server's reactions (favourites start empty). A video plays in the app's player (`witty.play({ item })`). Done since the port: Save original (PHO-033), Show on another device (`witty.cast`), `library.removed` (PHO-047).
- **Memory.** A library's index is 24 bytes a picture (where its id is, folder, flags, taken, place; no titles, which are fetched for the page shown), and the text of the ids beside it (at most 5 MB, after which a library is cut off as it is at 200000 pictures; `a_big_library_fits_the_memory_budget` asserts under 12 MB). At most two indexes are kept, one library is read at a time and room is made first; the worst case with ids as text has not been measured. More than 20000 folders are told apart as "Other folders".
- **A library's top folder** is read as the part of the first file's name before the last `/`.
- **The map's pins** group in a grid in Mercator space (at most 300 groups) and the fit to all pictures does not know the antimeridian.
- **Profile and limits.** The kind of profile (`adult`, `kids`, `guest`) is read from the person's `profile`; "limited" is the host's `limited` flag. If the host sends other names, `can_post` needs the new names.
- **Account names** need the `users.read` permission (asked, with a reason).
- **Per-person settings.** The map's outline choice is the person's `mapOutline` setting (it was kept per device).
- **RAW previews** go through `media.read` with range reads, not a local path; the module holds at most the preview's start in memory and streams the rest.
- **Cross builds for Windows and Linux** of the module need a C compiler for those systems (SQLite is built in). Only `witty-photo-meta` could be checked for both here.

## Beyond the port (0.10 improvements)

Go parity was the floor. Built on top of it, all in the views and drawn from the shared view tokens (no per-platform variants):

- **Pictures at the screen's width** (`sizes.ts`, `sizes.test.mjs`): a tile asks the host for the next width step above what its place on the screen needs at the screen's density (160 to 960), not a fixed 480; the viewer asks for a preview about half the screen and a full picture the width of the screen, and the widest (4096) only once zoomed past 1.5.
- **One observer for every tile, and a settle time** (`visible.ts`): a month of thousands of pictures no longer makes thousands of observers, and a picture is asked of the host only after its tile has stayed near the screen for 70 ms, so a quick scroll past a month asks for none. Days use `content-visibility: auto`.
- **Grid keys** (`gridnav.ts`, `gridnav.test.mjs`): the arrow keys, a remote's D-pad, Home and End move between tiles (only the 300 nearest are measured).
- **Selecting** (`selection.ts`, `selection.test.mjs`): Shift with a click chooses a run, "Select day" chooses or clears a whole day, Ctrl or Command with A chooses what is loaded, Escape stops, pressing and holding a tile on a touch screen starts choosing; the count is said in a live region.
- **The viewer** (`zoom.ts`, `zoom.test.mjs`): zoom about the pointer (wheel, double click or tap) and with two fingers, the picture cannot be dragged out of sight, Escape zooms out before it closes, Home and End, the position ("3 of 40") shown and said, Tab stays inside, the next two pictures and the one before are prepared. **Bug fixed:** the viewer was remounted at every step, which stopped a slideshow after one picture; it now keeps going (`scripts/browser.mjs` checks two steps).
- **Motion:** pictures fade in, the viewer opens with a fade and a step slides the picture in from its side; all of it off under `prefers-reduced-motion`.
- **Accessibility:** the tabs follow the tabs pattern (arrows, Home, End, one tab stop, a tab panel), tiles say RAW and favourite, the viewer is a modal that holds Tab.
- `release` builds use `opt-level = 3`.

Removed with the rule that 0.10 reads nothing of 0.9: the test that opened a database made by the Go version, and the Go test name `valid_map_tiles_checks`.

Gaps in the host or SDK, not worked around: a library page cannot ask the host for pictures in a batch (`witty.image` is one picture a call); the SearchBox and FilterBar sorts (author, year) of the catalogue are not in the module's reach; `witty test` calls feature examples without a person.
