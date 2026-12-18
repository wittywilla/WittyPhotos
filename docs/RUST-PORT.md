# The Rust port

WittyPhotos was a Go program (module API 6). It is now a Rust module on module API 7 (`witty.json`, `api.json`, `settings.json`). This file says what became what, which tests prove which behaviour, and what the Host API could not do.

Two crates: `crates/witty-photo-meta` (EXIF, picture sizes and RAW previews from bytes, no dependencies, no decoding) and `crates/wittyphotos` (the module: albums, the map, the two SDUI sources, scan describe and identify).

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

## Tests: Go to Rust (28 Go; 53 Rust in two crates, 26 in `npm test`)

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
| `TestValidMapTiles` | `tests::valid_map_tiles_checks` (and `valid_map_tiles_and_credit`) |
| `TestEventsForget` | `tests::events_forget` |
| `TestUninstall` | `tests::uninstall` |
| `TestSources` | `tests::sources` |
| `TestIntegrationRoutes` | `tests::integration_routes` (now api.json against `ROUTES`) |
| `TestStore` | `store::tests::store` |
| `TestSDUIFile` | `scripts/test-web.mjs` "screens.json takes the views by name" and `witty screens check --strict` |
| `TestServerReadsIt` | `scripts/test-web.mjs` (views and pages) and `scripts/browser.mjs` (the pages in a browser) |
| `TestIntegrationFile` | none: there is no `integration.json`; `witty check --strict` reads `witty.json` |

New tests with no Go twin: `store::tests::a_database_made_by_the_go_version_opens`, `scan::tests::stems`, `tests::identify_claims_raw_files`, `tests::describe_gives_what_the_server_keeps`, `tests::bodies_over_the_limit_are_refused`, `tests::who_is_asking`, `tests::manifest_matches_the_program`, `tests::clocks_and_months`, `tests::entries_read_what_the_server_says`, `tests::timeline_months_and_pages`, `tests::me`, `tests::libraries_search_and_folders`, `tests::favourites`, `tests::photo_details`, `tests::map_groups`, `tests::scan_from_the_page`, `tests::map_outline_choice`, `tests::tile_hosts_are_the_views_images`; for the pages `scripts/test-web.mjs`, `web/app/format.test.mjs`, `web/app/photoUrls.test.mjs`, `web/app/mapMath.test.mjs` and `scripts/browser.mjs`; `tests::dates_come_from_file_names`, `tests::entries_read_dates_and_live_photos`, `tests::describe_reads_headers_only`, `tests::exif_date_beats_the_name`, `web/app/slideshow.test.mjs`, `tests::problems_carry_the_old_words`, `witty-photo-meta` `tests::header_checks_hold`.

Routes are exercised through the same functions the router calls (`routes::do_*`), over an in-memory stand-in for the Host API. `witty test` additionally runs the real process and checks every route against `api.json`.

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
| PHO-008 | full, with a change: the tile host must be one of the seven the map view lists in `views.map.images` (the view's content rules allow no other) | `map`, `tile_hosts_are_the_views_images`, `integration_routes` |
| PHO-009 | full for the checks; partly for `settings.json`, which `witty check --strict` accepts but no Rust test applies the schema (its pattern lists the same hosts as `TILE_ORIGINS`, which `tile_hosts_are_the_views_images` compares) | `map`, `valid_map_tiles_and_credit`, `tile_hosts_are_the_views_images` |
| PHO-010 | partly: the map's settings are in `settings.json` (the server's three, and the person's `mapOutline` with `x-witty-scope: person`); no test applies the schema or draws the form | `map_outline_choice`, `scripts/test-web.mjs` |
| PHO-011 | full | `sources` |
| PHO-012 | full | `sources` |
| PHO-013 | partly: the `recentlyAdded` source is the app's, used as the fallback grid of each view and by the preset; `witty screens check` proves the file, no test draws it | `scripts/test-web.mjs` (screens), `witty screens check --strict` |
| PHO-014 | partly: the five pages are in `screens.json` (`wittyphotos-library` with `match.libraryKind: photos`, `wittyphotos`, `wittyphotos-albums`, `wittyphotos-album`, and the new `wittyphotos-map`); the "Photo map of ..." rows of the old Photos page are not there (a repeated section needs a source) | `scripts/test-web.mjs` (screens), `witty screens check --strict` |
| PHO-015 | full for the declaration and the page; partly for the pictures: the views run in a browser against a made-up host | `scripts/test-web.mjs` (views), `scripts/browser.mjs` |
| PHO-016 | full | `scripts/test-web.mjs` (screens) |
| PHO-017 | full | `scripts/test-web.mjs` (screens) |
| PHO-018 | partly: tabs Timeline, Albums, Favorites, Folders, People & places open and answer; Map goes to the map page (`witty.navigate`, the page's form unconfirmed against a real app); the tab is not kept in an address (a view has none) | `scripts/browser.mjs` |
| PHO-019 | full for the data and the wording; the grid is checked in a browser | `clocks_and_months`, `timeline_months_and_pages`, `format.test.mjs`, `scripts/browser.mjs` |
| PHO-020 | full for the search; the box is not driven in a browser | `libraries_search_and_folders` |
| PHO-021 | full for the data; the heart is not driven in a browser | `favourites`, `scripts/browser.mjs` (the favourites tab) |
| PHO-022 | partly: the album routes are proven (PHO-001 to 007); the cover grid and the Albums tab show in a browser; adding from the viewer is driven in a browser; Share is the app's ("Open in the app") | `albums_made_and_seen`, `owner_or_admin_changes`, `scripts/browser.mjs` |
| PHO-023 | partly: the limits are the server's (name 200, description 4000, shared); the form itself is not driven in a browser | `names_and_limits` |
| PHO-024 | partly: adding and removing pictures is proven; the selection bar and the dialog are not driven in a browser | `items_visible_only`, `owner_or_admin_changes` |
| PHO-025 | full for the data; shown in a browser | `libraries_search_and_folders`, `scripts/browser.mjs` |
| PHO-026 | full: marked Planned, looks at no picture | `scripts/browser.mjs` |
| PHO-027 | partly: Scan (administrators only) starts a rescan and says Scanning... until the scan finishes; the counts "done/found" are not available | `scan_from_the_page` |
| PHO-028 | partly: next, Escape and the details open in a browser; zoom, pan, swipe, wheel and the rest of the keys are not driven | `scripts/browser.mjs` |
| PHO-029 | full: 2, 3, 5, 8 and 15 seconds, 5 by default, the next picture wraps at the end and skips clips; the rules are `web/app/slideshow.ts`; the browser check starts one at 2 s, sees it step on and stop | `slideshow.test.mjs` (choices, default, order), `scripts/browser.mjs` |
| PHO-030 | full: a picture with a clip beside it (a second file ending `.mov`, `.mp4` or `.m4v`) is `live` in its details; the viewer asks the bridge for the clip (`witty.image(item, { kind: 'motion' })`) and shows a Live button when it answers with an address, and hides it when the host answers WM4008 (no clip). The clip plays inline, muted and looping, on the picture, on press and hold (350 ms) or hover (600 ms) of the picture, and while the Live button is held (a short press or the keyboard toggles it); a clip that won't load is asked for again once, as the address lasts ten minutes. The app's player (`witty.play`) is not involved. The clip is not found by the module's scan, the server pairs it (see Gaps) | `entries_read_dates_and_live_photos`, `slideshow.test.mjs` (when it is live, the plan, the address and the no-clip answer, hold and hover), `scripts/browser.mjs` (holding the Live button starts a muted, looping `<video>` from the bridge's address and letting go stops it) |
| PHO-031 | full for the data, with a change: a favourite is the module's own, not a server reaction; the old reactions are not imported | `favourites` |
| PHO-032 | partly: add to album is built and driven in a browser from the viewer; Share and Show on another device are replaced by "Open in the app" (`witty.navigate` to the item), which the browser check asks for | `scripts/browser.mjs`, `items_visible_only`, `owner_or_admin_changes` |
| PHO-033 | full for the details; Save original is not built (a view cannot download) | `photo_details`, `scripts/browser.mjs` |
| PHO-034 | full for the maths and the grouping; shown in a browser | `map_groups`, `mapMath.test.mjs`, `scripts/browser.mjs` |
| PHO-035 | full for the choice (now a person's setting) and the hosts; the broken-tiles notice is built and not tested; the browser check draws the outline only | `map_outline_choice`, `tile_hosts_are_the_views_images`, `mapMath.test.mjs`, `scripts/browser.mjs` |
| PHO-036 | full | `photoUrls.test.mjs` |
| PHO-037 | full | `scripts/test-web.mjs` (views), `scripts/browser.mjs` |
| PHO-038 | full for the file; the takeover itself is the app's | `scripts/test-web.mjs` (screens), `witty screens check --strict` |
| PHO-039 | full | `parse_exif`, `containers`, `describe_gives_what_the_server_keeps` |
| PHO-040 | full | `dimensions` |
| PHO-041 | full | `raw_preview`, `exif_and_preview_keep_their_errors` |
| PHO-042 | full | `raw_extensions_are_the_25_of_the_manifest`, `manifest_lists_raw_extensions`, `identify_claims_raw_files` |
| PHO-043 | partly: now `/exif`, `/preview` and scan describe; no helper process | `calls`, `exif_and_preview_keep_their_errors` |
| PHO-044 | full | `store::tests::store`, `a_database_made_by_the_go_version_opens` |
| PHO-045 | full | `albums_made_and_seen`, `items_visible_only`, `owner_or_admin_changes` |
| PHO-046 | full | `kids_and_guests_only_look`, `albums_made_and_seen` (limited account), `who_is_asking` |
| PHO-047 | partly: `user.deleted` full; the module still drops the albums of libraries the server no longer has at a scan's end (the Host API now has `library.removed`, not yet used) | `events_forget` |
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

- **Pictures are checked by `ids`.** The Host API now filters `listItems` by `ids` (at most 500); the module uses it. Its `library.removed` event is not used yet: the module still drops a gone library's albums at the next scan.
- **Ids are strings.** Library and item ids are numbers in the stored albums and strings on the Host API. The module reads decimal strings and ignores any id that is not a number. WittyStudio's made-up host uses names such as `item-5`, so the module cannot run in it: `scripts/browser.mjs` is its own host.
- **A view reaches only the module's routes.** It holds no token and cannot call the server's photo API, so the module reads each library through the Host API (page by page, at most 200000 pictures a library, kept 30 s per person) and serves the months, pages, folders, places and details itself.
- **A view cannot load pictures itself.** Addresses come from `witty.image` (at most 10 minutes; the page asks again once on a failure). RAW thumbnails therefore depend on the server's own picture pipeline, not on `/preview`.
- **The server's scan must put a live photo's clip into its one item.** It did, in Go, by name; the module's `identify` cannot see siblings. The viewer plays the clip through the bridge's `image` kind `motion`, which answers the address of the clip or the problem WM4008 when the item has none.
- **Not in the pages yet:** upload from the page, the share dialog, showing a picture on another device, Save original, steering the viewer remotely, the server's reactions (favourites start empty), and a scan's done/found counts. A video plays in the app's player (`witty.play`).
- **Memory.** A library's index is 24 bytes a picture (id, folder, flags, taken, place; no titles, which are fetched for the page shown): 5.9 MB for 200000 pictures in 20000 folders (`a_big_library_fits_the_memory_budget` asserts under 12 MB). At most two indexes are kept, one library is read at a time and room is made first, so the worst case is about 17 MB for the indexes against the 32 MB limit. More than 20000 folders are told apart as "Other folders"; an item number past 32 bits is left out.
- **A library's top folder** is read as the part of the first file's name before the last `/`.
- **The map's pins** group in a grid in Mercator space (at most 300 groups) and the fit to all pictures does not know the antimeridian.
- **Profile and limits.** The kind of profile (`adult`, `kids`, `guest`) is read from the person's `profile`; "limited" is the host's `limited` flag. If the host sends other names, `can_post` needs the new names.
- **Account names** need the `users.read` permission (asked, with a reason).
- **Per-person settings.** The map's outline choice is the person's `mapOutline` setting (it was kept per device).
- **RAW previews** go through `media.read` with range reads, not a local path; the module holds at most the preview's start in memory and streams the rest.
- **Cross builds for Windows and Linux** of the module need a C compiler for those systems (SQLite is built in). Only `witty-photo-meta` could be checked for both here.
