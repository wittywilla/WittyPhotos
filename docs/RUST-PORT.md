# The Rust port

WittyPhotos was a Go program (module API 6). It is now a Rust module on module API 7 (`witty.json`, `api.json`, `settings.json`). This file says what became what, which tests prove which behaviour, and what the Host API could not do.

Two crates: `crates/witty-photo-meta` (EXIF, picture sizes and RAW previews from bytes, no dependencies, no decoding) and `crates/wittyphotos` (the module: albums, the map, the two SDUI sources, scan describe and identify).

## Files kept

`module.json` and `integration.json` stay because the web part needs them: `kit/web/build-bundle.mjs` reads `module.json`, `scripts/test-web.mjs` reads `integration.json` and `sdui.json`, and `release.yml`/`tag.yml` read the version from `module.json`. `sdui.json`, `web/`, `ui/sdui` data and the TypeScript are untouched (the Go `ui/ui.go` that wrote `sdui.json` was deleted with every other `.go` file, so the JSON is now the source). The release workflows still use the Go release tool and are not changed.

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
| `ui/ui.go` | `sdui.json` (static) |

## Tests: Go to Rust (28 Go, 40 Rust)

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
| `TestIntegrationRoutes` | `tests::integration_routes` |
| `TestStore` | `store::tests::store` |
| `TestSDUIFile` | `tests::sdui_file` (checks the file's sources and settings against the module and `settings.json`; the Go kit's golden check has no Rust equivalent) |
| `TestServerReadsIt` | `tests::server_reads_it` (pages and the timeline view; the Go validator has no Rust equivalent) |
| `TestIntegrationFile` | `tests::integration_file` (shape only; the Go parser has no Rust equivalent) |

New tests with no Go twin: `store::tests::a_database_made_by_the_go_version_opens`, `scan::tests::stems`, `tests::identify_claims_raw_files`, `tests::describe_gives_what_the_server_keeps`, `tests::bodies_over_the_limit_are_refused`, `tests::who_is_asking`, `tests::manifest_matches_the_program`, `tests::problems_carry_the_old_words`, `witty-photo-meta` `tests::header_checks_hold`.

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
| PHO-008 | full | `map`, `integration_routes` |
| PHO-009 | full for the checks; partly for `settings.json`, which `witty check --strict` accepts but no Rust test applies the schema | `map`, `valid_map_tiles_and_credit`, `sdui_file` |
| PHO-010 | partly: the page is the static `sdui.json`, its keys are checked against `settings.json`, the rendering is not | `sdui_file` |
| PHO-011 | full | `sources` |
| PHO-012 | full | `sources` |
| PHO-039 | full | `parse_exif`, `containers`, `describe_gives_what_the_server_keeps` |
| PHO-040 | full | `dimensions` |
| PHO-041 | full | `raw_preview`, `exif_and_preview_keep_their_errors` |
| PHO-042 | full | `raw_extensions_are_the_25_of_the_manifest`, `manifest_lists_raw_extensions`, `identify_claims_raw_files` |
| PHO-043 | partly: now `/exif`, `/preview` and scan describe; no helper process | `calls`, `exif_and_preview_keep_their_errors` |
| PHO-044 | full | `store::tests::store`, `a_database_made_by_the_go_version_opens` |
| PHO-045 | full | `albums_made_and_seen`, `items_visible_only`, `owner_or_admin_changes` |
| PHO-046 | full | `kids_and_guests_only_look`, `albums_made_and_seen` (limited account), `who_is_asking` |
| PHO-047 | partly: `user.deleted` full; `library.removed` does not exist in the Host API, so a scan's end drops the albums of libraries the server no longer has | `events_forget` |
| PHO-048 | full | `uninstall` |
| PHO-049 | partly: `witty test` starts the real process and checks it; no Rust test starts it | `witty test` (not a cargo test) |
| PHO-050 | full for the routes; the Go validator for `integration.json` is not ported | `integration_routes`, `integration_file` |
| PHO-051 | full | `manifest_matches_the_program`, `witty check --strict` |
| PHO-052 | partly: builds are checked on the host system only (Windows and Linux cross builds of the module need a C cross compiler; `witty-photo-meta` is checked for both) | none |
| PHO-053 | full | `malformed`, `tags_claiming_huge_values_cost_little`, `raf_pointing_at_itself`, `fuzz_parse`, `header_checks_hold` |

## Gaps

What the Host API could not answer, and what was done instead.

- **No `ids` filter on `listItems`.** The Go handler asked about a set of pictures at once. The module asks `getItem` for each (16 at a time, at most 2000 per request). Slower for big batches; the answer is the same.
- **Ids are strings.** Library and item ids are numbers in the stored albums and strings on the Host API. The module reads decimal strings and ignores any id that is not a number.
- **No `library.removed` event.** `witty check` refuses it. The module listens to `library.scan.finished` and drops the albums of libraries the server no longer has.
- **Profile and limits.** The kind of profile (`adult`, `kids`, `guest`) is read from the person's `profile`; "limited" is any limit on the person. If the host sends other names, `can_post` needs the new names.
- **Account names** need the `users.read` permission (asked, with a reason).
- **Per-person settings and the old map query** (`zoom`, `bbox`) are not in this module: the map's own query is the server's.
- **RAW previews** go through `media.read` with range reads, not a local path; the module holds at most the preview's start in memory and streams the rest.
- **Cross builds for Windows and Linux** of the module need a C compiler for those systems (SQLite is built in). Only `witty-photo-meta` could be checked for both here.
