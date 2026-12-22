# horseACT

horseACT is a hachimi plugin to dump data at runtime.

## Installation

1. Install hachimi

Download and install Hachimi Edge from:

`https://github.com/kairusds/Hachimi-Edge/releases/latest`

2. Download `horseACT.dll`

Grab the latest `horseACT.dll` from:

`https://github.com/ayaliz/horseACT/releases/latest`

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
  "saveTTRaces": true,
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

Base URL for use with remote server.

### `fieldBlacklist`

Field names that should be omitted from dumped race data. The defaults remove identifiable or redundant fields and help keep saved files smaller.

### `saveCareerRaces`

If `true`, Career races are saved locally. Set this to `false` if you only want room-match style data and do not want Career race files written to disk.

### `saveTTRaces`

If `true`, Team Trials race result responses are saved locally. Set this to `false` to skip writing Team Trials output files.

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
