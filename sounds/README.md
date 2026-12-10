# Sounds

Put sound files for Iron & Grade here. A sound's key is its path inside this
folder without the file extension, using `/` between folders. For example,
`sounds/sfx/horn.ogg` overrides the key `"sfx/horn"` without changing code.
Supported formats are Ogg Vorbis (`.ogg`), Opus (`.opus`), WAV (`.wav`), FLAC
(`.flac`), and MP3 (`.mp3`).

## Custom Music Overrides

Drop custom music files (such as tracks generated with Treblo or Suno) into
`sounds/music/` using the slot names listed below:

- `sounds/music/title.ogg`
- `sounds/music/office.ogg`
- `sounds/music/tier1_grade.ogg`
- `sounds/music/tier2_municipal.ogg`
- `sounds/music/tier3_commercial.ogg`
- `sounds/music/tier4_civil.ogg`
- `sounds/music/tier5_mega.ogg`
- `sounds/music/emergency.ogg`

Any `.ogg`, `.opus`, `.wav`, `.flac`, or `.mp3` matching those slot names
replaces the starter soundtrack for that slot automatically.
