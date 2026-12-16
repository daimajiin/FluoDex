# Collection storage and preferences (1.2.33)

## Switching between separate collections

Open **Settings → Data Storage**.

- **Open existing collection…**: select the collection root containing
  `database/collection.sqlite` (selecting its `database` subfolder is
  also accepted). Photographs keep their existing relative paths.
- **Create new collection…**: select an empty folder. FluoDex creates a
  new, independent SQLite database and its companion directories. It refuses
  to initialize a nonempty folder or overwrite an existing database.
- **Recent collections → Open**: reopen one of the last six successful
  collection locations.
- **Use default folder**: select the original Documents/FluoDex collection
  (or create it if the folder is empty or absent).
- **Open FluoDex data folder**: view the currently active root in the OS.

Confirm the choice in the application. Changes take effect immediately,
without restarting. Saved records and photographs in other collections are
not transferred, deleted or merged. Unsaved form edits are discarded when
switching; save them first. Select separate collection roots, rather than a
folder inside another collection.

For example, two collections can live at `Minerals/Personal` and
`Minerals/Museum`, with the same independent layout in each:

```text
Personal/
  database/
    collection.sqlite
  specimens/
  backups/
  logs/
Museum/
  database/
    collection.sqlite
  specimens/
  backups/
  logs/
```

A database file alone does not include photographs. The collection root is
required because their paths are stored relative to it.

## Default folder and preferences

The existing default Documents/FluoDex location is retained for existing
installations (with the home directory as a fallback if Documents cannot
be resolved). The collection location and map preferences are stored
separately in the standard user configuration directory:

| OS | Preferences file (typical location) |
| --- | --- |
| Windows | `%APPDATA%/FluoDex/settings.json` |
| macOS | `~/Library/Application Support/FluoDex/settings.json` |
| Linux | `~/.config/FluoDex/settings.json` (or `$XDG_CONFIG_HOME/FluoDex/settings.json`) |

The active path, recent locations, Mountains switch and native window size
are independent of any database. Mountain visibility is shared by the
collection map and origin picker and also configurable in Settings → Map.
The old window-state file inside Documents/FluoDex is not reused or deleted.

## Handling an inaccessible collection

The program checks that the database and required directories can be
written and that an existing file is a recognized FluoDex database. If a
switch fails, the current collection remains open and the saved active
location is unchanged. If a new database was created but saving the
preferences failed, it remains in the chosen folder and can later be
opened as an existing collection.

If the saved location is missing or inaccessible on startup (e.g. an
unplugged drive or read-only database), a recovery screen allows retrying
or opening another collection. No automatic fallback database is created.
Fix filesystem access permissions or choose another independent writable
folder. Avoid live SQLite databases on unreliable network or sync storage,
and keep regular backups of the entire collection root. Do not remove
SQLite WAL/SHM sidecars manually.

As with earlier versions, opening a supported older collection applies
normal schema migrations and may generate missing photo thumbnails; it
does not copy any contents between collections.
