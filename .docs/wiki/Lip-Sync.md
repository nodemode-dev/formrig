# Lip sync

Lip sync turns a WAV file into a clip with viseme and jaw tracks on the face shapes. The face needs shapes first: `jawOpen` and the visemes from [Shapes](Shapes). The pane reports whether the face is ready.

## Make a track

1. Open the Face tab, lip sync section.
2. Choose a WAV file (PCM 8, 16, 24 or 32 bit, or float; any channel count is averaged to mono). In the browser the file is uploaded to `<data>/audio/` through `POST /api/files/store?kind=audio` (512 MB cap).
3. Pick a method and press Generate.

| Method | Needs | How |
| --- | --- | --- |
| Basic | nothing extra | 10 ms frames, 30 ms windows: loudness decides open or closed, high-band energy decides fricatives (B), the spectral peaks F1 and F2 decide the vowel shape. A silence up to 120 ms is a closure (A) |
| Rhubarb | the Rhubarb Lip Sync add-on (MIT) | phoneme timing from Rhubarb; an optional dialogue text improves it |
| Audio2Face-3D | NVIDIA's SDK | a slot only: FormRig never downloads the model; the button opens the licence page |

Shape choice in Basic is rough by design; timing is accurate to about 20 ms on synthetic speech. Cues map to the viseme shapes through the mapping table (Meta visemes `sil PP FF TH DD kk CH SS nn RR aa E I O U`; the older names `ih`, `oh`, `ou` resolve to `I`, `O`, `U`). A viseme expression you have defined replaces the default mapping. The jaw loudness envelope scales `jawOpen` between 0.5 and 1.

The result is a new clip with one morph track per mesh that has an ARKit shape, one key per frame, and the cue boundaries blended by a smoothstep. The track list stores the audio, cues and source in the document. Applying again regenerates after you change an expression.

## Playback

The audio follows the clip strip. Play, scrub or loop the clip and the audio starts at the clip time plus a measured latency, drift is corrected by small playback-rate changes, and a seek happens only when the error exceeds 250 ms. Paused or scrubbed audio is parked at the clip time. A viseme lane under the strip shows the cues. The audio is silent outside the track's range and pauses when the tab is hidden.

## Rhubarb add-on

Install it from the lip sync pane after accepting the licence (Local only off). FormRig reads the latest official release for your platform, accepts only the project's release URLs, checks the sha256 when the API gives one, and runs `rhubarb -f json` with the extended shapes.

## Limits

- Cues are not re-run for you when an expression changes; press Generate again.
- Audio is not embedded in exported GLB, FBX or VRM files; the clip carries the morph tracks.
- A real Rhubarb install was not exercised in every build environment.
