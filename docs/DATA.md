# What WittyPhotos keeps

One SQLite database, `wittyphotos.db`, in a folder the program names (`witty_photo_meta::store`). A server
names the module's data folder; an app names its own. People, libraries and pictures are ids of the
program's own, kept as text. In an app with no server there is one person.

| Table | One row for | Columns |
|---|---|---|
| `albums` | an album | `id`, `library_id`, `owner_id`, `name`, `description`, `shared`, `cover_item`, `created_at`, `updated_at` |
| `album_items` | a picture in an album | `album_id`, `item_id`, `added_at` |
| `favorites` | a picture someone keeps under the heart | `user_id`, `item_id`, `library_id`, `added_at` |
| `schema` | the version of the above | `version` |

Times are Unix seconds.

## Taking it elsewhere

The operations `exportKept` (`GET /kept`) and `importKept` (`POST /kept`) give and take what one person keeps,
as `{"items": {"<item id>": {"favourite": true, "albums": [{"name": "Trip", "description": ""}]}}}`, the
module's part of a `witty-kept` document (the SDK's docs/APP.md). Albums are the person's own, joined by name
within the picture's library and made private; albums others shared are theirs to take. Taking the same
document in twice changes nothing, and what was removed somewhere else is not removed here.
