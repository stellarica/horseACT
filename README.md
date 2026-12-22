# horseACT

horseACT is a hachimi plugin to dump data at runtime.

This is a fork of [ayaliz/horseACT](https://github.com/ayaliz/horseACT). See
[Changes in this fork](#changes-in-this-fork) for what differs from the original.

## Changes in this fork

Compared with upstream horseACT 1.1.7:

- **Saved races are sorted into sub-folders** instead of one flat folder per mode
  (see [Folder layout](#folder-layout)):
  - Champions Meeting by CM number, round and day (`CM23/Round 1/Day 2`, `CM23/Finals`)
  - Team Trials by class, then date
  - Career by date
  - Room match and Practice room by date, then by time
- **Reads the game's `master.mdb`** (read-only) to know which CM is running and when each round
  and day starts, so CM folders follow the real schedule.
- **New config keys**: `championsMeetingNumber`, `teamTrialsClass` and `masterMdbPath`. They are
  read at save time, so edits apply without restarting the game.
- **Builds without the upload signing key**: an empty `HORSEACT_HMAC_KEY` falls back to the default
  key instead of failing the build (see [Remote upload and the HMAC key](#remote-upload-and-the-hmac-key)).
- **Docs**: the sample config now shows the real default `"saveTTRaces": false`.

Saving, the dumped file format and file names are otherwise unchanged.

## Installation

1. Install hachimi

Download and install Hachimi Edge from:

`https://github.com/kairusds/Hachimi-Edge/releases/latest`

2. Download `horseACT.dll`

Grab the latest `horseACT.dll` from:

`https://github.com/stellarica/horseACT/releases/latest`

Place it in your game folder root.

3. Enable the plugin in hachimi

Open `hachimi/config.json` in your game folder and add `horseACT.dll` to `load_libraries`:

```json
{
  "load_libraries": [
    "horseACT.dll"
  ]
}
```

4. Launch the game once

horseACT will create `hachimi/horseACTConfig.json`. Race files are saved under `Saved races` in your Documents folder by default.

## What horseACT saves

- Room Match races
- Champions Meeting races
- Practice Room races
- Career races, unless disabled in config
- Team Trials race results, unless disabled in config

## Folder layout

Files are sorted below `Saved races`:

```
Saved races/
  Champions meeting/CM23/Round 1/Day 1/   Round 1/Day 2/   Round 2/Day 1/   Round 2/Day 2/   Finals/
  Team trials/Class 6/2026-12-22/
  Career/2026-12-22/
  Room match/2026-12-22/15-04-31/
  Practice room/2026-12-22/15-04-31/
```

- **Champions Meeting**: the CM number, round and day come from the game's own schedule in
  `master.mdb`, using the time the race was saved (each CM day runs from one daily reset to the next).
  Races saved during registration go to `Registration/`. If `master.mdb` can't be read,
  `championsMeetingNumber` and the usual timetable (4 days registration, 2 days per round) are used.
- **Team Trials**: by class, then date. The class is read from the game's response when it is
  there; otherwise `teamTrialsClass` from the config is used (`Unknown class` if that is empty).
- **Career**: by date.
- **Room match / Practice room**: by date, then a folder per race named after the time it was saved.

## Configuration

After first launch, `hachimi/horseACTConfig.json` will contain:

```json
{
  "outputPath": "%USERPROFILE%\\Documents",
  "apiKey": "",
  "serverUrl": "",
  "fieldBlacklist": [
    "_ownerViewerId",
    "_viewerId",
    "owner_viewer_id",
    "viewer_id",
    "<SimData>k__BackingField",
    "<SimReader>k__BackingField",
    "CreateTime",
    "succession_history_array"
  ],
  "saveCareerRaces": true,
  "saveTTRaces": false,
  "championsMeetingNumber": 23,
  "teamTrialsClass": null,
  "masterMdbPath": ""
}
```

### `outputPath`

Base folder where the `Saved races` directory will be created.

### `apiKey`

API key for use with remote server.

### `serverUrl`

Base URL for use with remote server. Leave empty to only save files locally; nothing is uploaded
and the HMAC key is never used.

### `fieldBlacklist`

Field names that should be omitted from dumped race data. The defaults remove identifiable or redundant fields and help keep saved files smaller.

### `saveCareerRaces`

If `true`, Career races are saved locally. Set this to `false` if you only want room-match style data and do not want Career race files written to disk.

### `saveTTRaces`

If `true`, Team Trials race result responses are saved locally. Off by default; set it to `true` to
write Team Trials output files.

### `championsMeetingNumber`

Number used for the `CM<n>` folder when `master.mdb` can't be read. Whenever `master.mdb` identifies
the running CM, this value is updated automatically.

### `teamTrialsClass`

Your current Team Trials class (1-6), used for the `Class <n>` folder when the game's response does
not include it. When the class is detected from a response, this value is updated automatically.
Edits take effect on the next saved race; no restart needed.

### `masterMdbPath`

Optional full path to the game's `master.mdb`. Leave empty to auto-detect it next to the game
(`UmamusumePrettyDerby_Data/Persistent/master/master.mdb`).

## Remote upload and the HMAC key

When `serverUrl` is set, horseACT uploads selected data to `<serverUrl>/ingest/<endpoint>`. Each
upload is gzip-compressed and signed with HMAC-SHA256; the signature goes in the `X-Signature`
header, next to your `apiKey` in `X-API-Key`. The server recomputes the signature with the same key
and rejects uploads that don't match.

The key is compiled into the DLL from the `HORSEACT_HMAC_KEY` environment variable (64 hex
characters = 32 bytes). Without it, a placeholder key of all zeros is used, which only works with a
server that also uses that placeholder.

- **Only saving locally?** You don't need a key. Leave `serverUrl` empty.
- **Uploading to someone else's server?** Use that server's key (ask its operator); a key you
  generate yourself won't be accepted.
- **Running your own server?** Generate a key and give the same value to the server and the build:

  ```sh
  openssl rand -hex 32
  # or: python3 -c "import secrets; print(secrets.token_hex(32))"
  ```

## Building

```sh
cargo build --release          # target/release/horseACT.dll on Windows
cargo test
```

To embed an upload key, either put `HORSEACT_HMAC_KEY=<64 hex chars>` in a `.env` file in the repo
root (ignored by git) or set it as an environment variable before building.

Releases are built by GitHub Actions when a `v*` tag is pushed. The workflow reads the key from the
repository secret `HORSEACT_HMAC_KEY` (Settings → Secrets and variables → Actions); if the secret is
not set, the release uses the placeholder key.
