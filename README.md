# WittyPhotos

Reads what a photo says about itself, without decoding the picture: when it was taken, with what camera, where, and how big it is. WittyMediaServer's photo libraries use it, and you need it if you have one.

It's a module of [WittyMediaServer](https://github.com/wittywilla/WittyMediaServer) ([wittymediaserver.com](https://wittymediaserver.com)), on module API 6.

<!-- pictures -->

![A timeline of photos](docs/images/photos.webp)

<sub>The timeline in WittyMediaServer, with pictures from [Wikimedia Commons](https://commons.wikimedia.org/), under CC BY, CC BY-SA, CC0 or in the public domain; the server's [credits list](https://github.com/wittywilla/WittyMediaServer/blob/master/docs/images/CREDITS.md) names each.</sub>

![One photo filling the screen](docs/images/photos-viewer.webp)

<sub>The viewer, with pictures from [Wikimedia Commons](https://commons.wikimedia.org/), under CC BY, CC BY-SA, CC0 or in the public domain; the server's [credits list](https://github.com/wittywilla/WittyMediaServer/blob/master/docs/images/CREDITS.md) names each.</sub>

![Photos on a map](docs/images/photos-map.webp)

<sub>The map, with pictures from [Wikimedia Commons](https://commons.wikimedia.org/), under CC BY, CC BY-SA, CC0 or in the public domain; the server's [credits list](https://github.com/wittywilla/WittyMediaServer/blob/master/docs/images/CREDITS.md) names each.</sub>

![The Sharing and photos page in Settings](docs/images/settings-sharing.webp)

<sub>Settings, Sharing & photos, in WittyMediaServer.</sub>

<!-- /pictures -->

## What it does

- **Reads EXIF** from JPEG, TIFF, camera RAW, HEIC, AVIF, PNG and WebP files.
- **Reads picture sizes** from JPEG, PNG, GIF, WebP and BMP.
- **Pulls the largest JPEG preview out of a camera RAW file.** `module.json` lists the RAW extensions it takes.
- **Treats every file as untrusted.** Only a bounded part of each file is read, every offset is checked, and a malformed file gives an error or empty fields.

- **Keeps albums** in a database of its own: named sets of pictures in a photo library, private or shared with everyone who can open the library, each person seeing only the pictures they may.
- **Sets up the photo map:** whether it uses an online map, and which (Settings, Photos). Without one, nothing leaves the server.
- **Draws the photo screens:** the timeline, albums, favourites, folders, the map and the viewer in the web and desktop apps (its web part), and pages every app draws, televisions included (`sdui.json`).

The server keeps scanning photo libraries and what EXIF says about each picture, the pictures themselves, uploads and share links.

How to use it is in **Help** inside WittyMediaServer: see Photos.

## How to get it

An admin adds it from the module store inside WittyMediaServer: **Settings → Module store**, then **Browse**, then **Install** beside WittyPhotos. The range this version fits is in `witty.json`: WittyMediaServer 0.10.0-alpha up to 0.11, module API 7. The server takes modules made for its own series only: servers 0.9.x keep the 0.6.x line. How modules work on the server is in its [docs/MODULES.md](https://github.com/wittywilla/WittyMediaServer/blob/v0.9.0-alpha/docs/MODULES.md).

## What it needs

The [WittyModule](https://github.com/wittywilla/WittyModule) SDK for module API 7 (the `witty` crate, branch `sdk/witty-0.10`), with SQLite built in. It is written in Rust and needs WittyMediaServer 0.10.0-alpha or later in the 0.10 series. It keeps its albums in its own data folder, and asks for the data, library, media and users permissions (never the network).

## Platforms

A program is built for each system the server runs on, and the server uses the right one. This version's tests run on the machine that builds it; what runs on Windows, Linux and the other systems is stated in the release notes once it has been tried there.

## Building and testing

You need Rust 1.95 or newer and a C compiler (SQLite is built in).

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

```bash
cargo install --git https://github.com/wittywilla/WittyModule --branch sdk/witty-0.10 witty-cli --locked
witty check --strict
witty test
```

The last two check the manifest, the routes and the settings, and then run the module and measure it (its low-end profile among them). The web part (`web/`) is tested and built as CI does it:

```bash
npm ci
npm test
npm run build:bundle
```

That builds with WittyModule's web builder (`kit/web/build-bundle.mjs`, from a WittyModule checkout beside this one, or `WITTYMODULE=<checkout>`).

`crates/witty-photo-meta` reads EXIF, picture sizes and the JPEG inside a camera RAW file, and can be used on its own. Its parsers are tested with damaged and hostile input (`cargo test -p witty-photo-meta`). What became what in the move from Go is in [docs/RUST-PORT.md](docs/RUST-PORT.md).

## In every app: its server-driven UI

It carries its own `sdui.json` (the web part's file; the Go code that wrote it is gone, so it is edited by hand now): the page of every photo library (the timeline, with albums, favourites, folders, the map and people where the app has them; its albums and every photo elsewhere), the Photos page, a page of a library's albums and one of an album's pictures, the map's settings, and a row for the page editor's gallery.

The file is described in WittyMediaServer's [docs/SDUI-MODULES.md](https://github.com/wittywilla/WittyMediaServer/blob/v0.9.0-alpha/docs/SDUI-MODULES.md).

**Working on a Mac?** Start with WittyMediaServer's [MAC-START-HERE.md](https://github.com/wittywilla/WittyMediaServer/blob/v0.9.0-alpha/MAC-START-HERE.md): what to install, what to clone, and every Mac task in order: this module's is item 7.1 (wittywilla/WittyMediaServer#571).

## Licence

GNU Affero General Public License v3.0 (or later): see [LICENSE](LICENSE) and [NOTICE](NOTICE). If you redistribute it or build on it, please keep the NOTICE attribution. Each release archive carries a `THIRD-PARTY-NOTICES.txt` for what its programs link.

WittyPhotos is part of the WittyMediaServer project: [server repository](https://github.com/wittywilla/WittyMediaServer), [wittymediaserver.com](https://wittymediaserver.com).


<!-- module-kit -->
## Releasing

A version tag builds a program for every platform, signs the checksum list, and publishes a release that servers can install.

Versions move in small steps as work lands. The Go release tool's `bump` raises it
everywhere it is written (add `-part minor` for a bigger step). A bump isn't a release: nothing is
tagged or published until you tag it. CI fails when code changed since the last tag and the version
didn't, because tags never move.

To release:

1. Check that `version` in `module.json` is the one to publish, with the bump committed.
2. Tag that commit and push the tag: `git tag vX.Y.Z`, then `git push origin vX.Y.Z`. A tag with a
   suffix, such as `v1.2.0-beta`, is published as a prerelease.
3. Watch the *Actions* tab. The signing step uses the `WMS_SIGNING_KEY` secret of the `release` environment, and nothing is published without it.

To take a version back, run the *withdraw* workflow from the *Actions* tab. It adds the version to a signed list on the release tagged `withdrawals`, which servers read.

Licensed under AGPL-3.0-or-later: see [LICENSE](LICENSE) and [NOTICE](NOTICE).
<!-- /module-kit -->

## Legal

WittyPhotos is an independent open-source project. It isn't associated with, sponsored by or
endorsed by any publisher, rights holder, service or other media software project. It reads the
files you give it, and doesn't provide or check them. Any third-party names here only describe what
it works with, and belong to their owners. It's provided “as is”, with no warranty; see
[LICENSE](LICENSE). Local law applies to how you use it. This isn't legal advice.
