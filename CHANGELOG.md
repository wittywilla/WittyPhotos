# Changelog

What changed in WittyPhotos, newest first. What changed before it had a repository of its own is in the
[WittyMediaServer changelog](https://github.com/wittywilla/WittyMediaServer/blob/master/CHANGELOG.md).

## Unreleased

- **Setting up is in one place**: photo libraries are added and scanned in the server's Settings, Libraries, and the extra page for it is gone. With no library, Photos says what it is for and how to start. Album and map pages show their name again, and the map keeps no empty column for places.
- **No tab for what isn't there yet**: "People & places" only said that it was planned.
- **The pages follow the look**: its colors, corners and font, on a clear ground. The picture viewer stays dark.
- **Dates come right by themselves**: after an update the module reads the pictures' dates a few at a time, with nobody opening them.
- **Pictures without a date no longer land under today.** A picture is dated by what it says itself, else by its file's name, a folder's name or the file's own date, else it is under "Date unknown". A folder that names only a year or a month is shown as that.
- **The remote works in the photos on a television**: once in the view, the arrows move through the tabs, the search and the pictures.
- **On a phone the photos fill the width**, a picture alone in its day included.
- **The library's first row** has the title where the app's own pages have it and leaves room for the page's buttons; search is an icon where there is no room for it.
- **The module's warnings reach the server's log**, which they didn't before.
- **A picture that can't be shown says why**, with a way to try again, and the log names it once.
- **The map on a television** is drawn larger and the remote's arrows move between the controls.
- **The map on a television** is drawn larger, a control has the focus from the start with a clear ring, and the remote's arrows move between them.
- The viewer offers casting and sharing when the app says it can do them.
- A downloaded picture without its place keeps only the parts that draw it.
- The map leaves room for its buttons around the pictures.
## 0.8.0-alpha

- **With no photo library, Photos says so**, and an administrator has a button to add one. An empty library offers an administrator its scan.
- **Who sees where photos were taken** is the server's own setting now, for its pages and this module alike. The module's setting for it is gone.
- **Album pages in every app.** Making, editing and deleting an album, its cover, taking a picture out of it and favourites are on the pages every app draws, for those who may. The Photos page lists the maps and albums of your libraries.
- **The library page keeps its place.** The tab, the open album or folder and the search are in the page's address, so a reload and Back return to them.
- **A scan says how far it is:** files looked at, of how many, and pictures found.
- **Any map provider.** An administrator names the server (`mapServer`) and the path of its squares (`mapSquares`). The list of allowed providers and the `mapTiles` setting are gone.
- **Picture and library ids are text** in the routes and the database, as the host writes them.

Built on the SDK at revision `ac2013e`: pictures are drawn from the host's picture ids, the pages use the bridge's picture kinds, `play`, `navigate` and `back` as it documents them, and a removed photo library's albums are forgotten when the host says `library.removed`. The viewer can save the original file (up to 64 MB, through a module route and the bridge's `save`) and show the picture on another device (`cast`). Administrators get a Photo libraries page with the server's scan rows for each photo library. The map's settings are grouped. `docs/plans/parity/wittyphotos.md` lists every row with its test.

The photo pages are web views of module API 7: the timeline with the viewer and albums, and the photo map, served from the module's own routes. A picture with no date of its own is dated by its file name, a live photo shows a Live button and plays its clip on the picture (muted and looping, on press and hold or hover, from the address the host's bridge gives), and the slideshow and adding to an album from the viewer are tested. Favourites belong to the module, the map outline is a per-person setting.

## 0.7.0-alpha

### What's new

- **Written in Rust, for module API 7.** The program is a Rust module on the WittyModule 0.10 SDK, for servers 0.10.0-alpha and later in the 0.10 series. It does what the Go program did: what a photo says about itself, albums, the photo map and its settings, and the two sources the apps draw albums from. Its manifest is `witty.json`, its routes `api.json`, its settings `settings.json`.
- **The server asks it about photos through the scan.** Describing a photo gives its date, offset, camera, lens, exposure, position and size; camera RAW files (25 endings) are claimed by the module itself.
- **RAW previews and EXIF over two routes** (`/preview`, `/exif`) in place of the Go helper's `read`, `dimensions` and `preview` calls. The refusals keep their names: `bad-call`, `no-preview`, `no-exif`.

### Changed and fixed

- **Pictures are checked one by one against the library** (the server's list call can't be asked about a set of numbers), sixteen at a time.
- **Bodies are refused above their limit** (16 KB for an album, 64 KB for a list of pictures) with 413, before they are read.
- **Taking the module off** can keep the albums or remove the data folder, and a library that is gone takes its albums at the next scan.
- **Only the data, library, media and users permissions** are asked for, each with its reason. Nothing leaves the server.

### Developer notes

- `crates/witty-photo-meta` has the EXIF, picture-size and RAW-preview readers, with no dependencies, and every test of the Go parsers with the same inputs. `crates/wittyphotos` is the module.
- The Go files, `go.mod` and the `wittymodule` check are gone. `module.json`, `integration.json` and `sdui.json` stay for the web part and its build; `docs/RUST-PORT.md` says what became what.
- CI runs `cargo fmt --check`, `cargo clippy`, `cargo test`, `witty check --strict` and `witty test`. The release workflows still use the Go release tool and are unchanged.

## 0.6.0

### What's new

- **Made for WittyMediaServer 0.9.** Module API 6, built with WittyModule 0.6.0, for servers 0.9.0-alpha to 0.9.x. Servers 0.8.x keep the 0.5.x line.

### Changed and fixed

- **Opening a photo shows the photo.** The viewer asked for the full-size picture at an address the server doesn't know when the web app is signed in on the server's own address, so only the picture's name showed (#27).
- **Nothing draws over the photo viewer.** The server's top bar was drawn over it; the viewer now covers the whole window at every size (#27).
- **In TV mode the viewer's buttons don't name computer keys** in their tooltips, and the picture's spoken label speaks of the remote's OK button.
- **A page that can't load says so,** with Try again, instead of saying there are no pictures, albums or folders. A month of the timeline that didn't arrive is asked for again when it scrolls back into view, instead of staying blank.
- **Empty pages say what to do:** no favorites, no albums, an empty album or folder, and a search with no results each have their own words.
- **Made for 0.9 servers:** the selection bar and "Jump to a year" use the bar height the server measures, with no fallback for older servers (#26).

### Developer notes

- `photoUrls.ts`: `fullPhoto()` builds the full picture's address with the app's `mediaUrlQ`, instead of the app's `photoFull`, which adds `&v=` to an address with no `?` when there's no token in it (filed for the server). Tested in `photoUrls.test.mjs`.
- `PhotoViewer.tsx` renders into `document.body` with `createPortal` (react-dom is shared with modules): the app's `main.content` is a size container, which stacks a fixed child under the top bar.

## 0.5.6

- **Nothing on the timeline slides under the top bar.** The selection bar and the "Jump to a year" list stick below the bar however tall it is, the floating glass bar included, using the room the bar measures (`--bar-space`) instead of a fixed 64 or 76 pixels. Older servers keep the old numbers.

## 0.5.5

- **Updated dependencies:** react-router-dom from 7.18.5 to 7.18.6; github.com/wittywilla/wittymodule from 0.5.4 to 0.5.5; actions/setup-go from 7.0.0 to 7.1.0.

## 0.5.4

- **Updated dependencies:** esbuild from 0.27.7 to 0.28.2.

## 0.5.3

- **The map speaks the remote's language on a television.** In TV mode its hint says to press OK to move the map with the arrows and Back when done, instead of naming the + and − keys and Tab, which a remote doesn't have.
- **Zoom the map with a remote:** while moving the map, Channel up and Channel down zoom in and out (as Page Up and Page Down do on a keyboard). The zoom buttons still work everywhere.

## Developer notes for 0.5.3

- `PhotoMap.tsx`: the hint reads the server's TV mode (`html.tv-mode`), and `ChannelUp`/`ChannelDown` zoom while moving.
- `scripts/test-web.mjs` imports the built bundle by file URL, so `npm test` also runs on Windows.

## 0.5.2

- The README's pictures are retaken from WittyMediaServer 0.8.0-alpha.

## 0.5.1

- The first published release on module API 5, with the WittyModule 0.5.4 workflows. The tag v0.5.0 was made with workflows that couldn't build it and was never published.

## 0.5.0

- Built on WittyModule 0.5.4 and module API 5.
- **WittyPhotos 0.5.0: module API 5, owning albums, the photo map's settings and its screens.** It is now a service (WittyModule 0.5.2's `service`): the server's scans ask it for a photo's EXIF, size and RAW preview as service calls (`read`, `dimensions`, `preview`), and it answers its own routes at `/api/modules/wittyphotos/...`, listed in `integration.json`:
  - **Albums** (`GET`/`POST /albums`, `PUT`/`DELETE /albums/{id}`, `GET`/`POST`/`DELETE /albums/{id}/items`), kept in its own SQLite database in its data folder, starting empty. The rules are the server's as they were: a name of up to 200 characters, 200 albums for an account that isn't an administrator, batches of up to 2000 pictures, Kids and Guest profiles look but don't change. What a person sees of an album, its count and its cover, are always only the pictures the server says they may see.
  - **The photo map's online map** (`GET /map`), from its own settings (Settings, Photos: whether to use one, its address of map squares, its credit), checked as the server checked them.
  - An account that goes takes its albums with it, and so does a library; removing WittyPhotos without keeping its data removes its folder.
  - It asks for the `network` permission as well as `data`: a service listens for the server on this machine, which the server's sandbox only allows a helper with a network. It reaches nothing else: the online map's squares are fetched by each viewer's own device.
- **Albums on every app** (`sdui.json`, written from package `ui`): an Albums row on a photo library's page and on the Photos page, a page of a library's albums and a page of an album's pictures, for the Apple TV and Android TV apps among others. The web and desktop apps' views of a library (`wittyphotos.timeline`, `wittyphotos.map`) are its bundle's.
- **Its screens in the web app** (`integration.json` `web`, `register` in `web/`): a photo library opens at `/photos/library/{id}`, drawn by its web part: the timeline, albums, favourites, folders, the map and the picture viewer, moved file for file from WittyMediaServer's web app (`PhotosLibrary`, `PhotoMap`, `PhotoViewer`, `mapMath`) with their stylesheet, built with WittyModule's kit (`npm run build:bundle`). An album's link for people without an account shares its pictures as they are when it's made (the server's share links of a set of pictures).

## 0.4.0

- **Module API 4**, for WittyMediaServer 0.8.0-alpha and later: the module carries its own server-driven UI in `sdui.json`, which `wittymodule pack` puts in every archive.
- **Its own server-driven pages** (`sdui.json`): the page of every photo library (the timeline, with albums, favourites, folders, the map and people, where the app has it; every photo in a grid on televisions and phones) and the Photos page, and a row for the page editor's gallery.
- **WittyPhotos 0.4.0:** Fits WittyMediaServer 0.8.x.

- Module API 3 and WittyMediaServer 0.6.0-alpha: this is how a server gets it now, with no copy compiled in.
- **Fixed, serious:** a 100-byte file with a Fuji RAW header recursed until the program ended, so a helper or a server reading it crashed, every time it read it. A crafted TIFF or RAW no longer takes minutes to read.
- WittyPhotos is now a project of its own, developed and released from this repository.
