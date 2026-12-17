# AI models and bring-your-own recipes

FormRig can use a rigging model to propose a skeleton and skin weights. Models are optional. Their code and weights are never part of FormRig; they are downloaded after you accept their licences, into their own folder and their own Python environment, and they run in a separate process. Results arrive as candidates that you compare with the live rig before you apply or blend them.

## Built in

| Model | Kind | Task | Notes |
| --- | --- | --- | --- |
| Stub | local, no download | skeleton, optional nearest-bone weights | places a humanoid skeleton from the mesh; used to try the flow |
| Tripo, Meshy, Anything World | cloud | rigging service | your own key, Local only off. See [Cloud and Local only](Cloud-and-Local-Only) |

A model that cannot run here (for example, no NVIDIA GPU) says why and offers a cloud model or FormRig's own bind instead.

### On a machine without a GPU

Tried on a machine with no NVIDIA GPU:

- The list shows each recipe you have installed as unable to run, with the reason "no NVIDIA GPU". Pressing Run answers that the model is unavailable and offers the cloud and geometric choices. The Install button does not check hardware, so it will start downloading several GB; read the reason before pressing it.
- The Stub model runs end to end: 0.9 s, 22 joints, 16,340 vertices bound by the voxel method, convention VRM, and apply works.
- The four recipes install their files with `loader.py install` (no download), refuse without the two consent flags and a second install without `--force`, and appear in the list as Own. The size shown before consent is 5,545.7 MB for UniRig.
- **Make-It-Animatable is a recipe now, and its install was fixed in v0.13.0.** Before, its install stopped at 32 percent with "No matching distribution found for fvcore": `fvcore` (a dependency of PyTorch3D) and `iopath` ship only as source on PyPI, and the installer allows binary wheels only. The recipe's manifest now carries `"source_builds": ["fvcore", "iopath"]`, and the installer adds `--no-binary fvcore,iopath` for exactly those two names. Checked in a scratch Python 3.11 environment with the installer's own command line: without the list the install is refused in 0.7 s, with it both packages build from source in 11.0 s and import; a third source-only package was still refused. The rest of the Make-It-Animatable install (the torch stack, `pytorch3d` from its third-party wheel index, `bpy`, the weights) was not run here, so it is not known to complete.

## Bring-your-own recipes

Make-It-Animatable, UniRig, SkinTokens, MagicArticulate and Puppeteer are not built in. UniRig, SkinTokens, MagicArticulate and Puppeteer use or vendor code from the Michelangelo shape encoder, whose code licence (GPL-3.0) and checkpoint card (LGPL-3.0) disagree; Puppeteer's skinning stage also needs PartField under a non-commercial licence. Make-It-Animatable has no such conflict, but its environment installs `bpy` (Blender as a Python module, GPL-3.0), which FormRig will not install by itself, and it needs the gated `bones.fbx` template from the Hugging Face dataset jasongzy/Mixamo. FormRig therefore does not offer them in the model list by default. It documents each as a recipe that you install yourself, and still shows every licence note first. The recipes panel lists them with the exact install line.

For Make-It-Animatable, after installing the recipe and pressing Install, download `bones.fbx` with your own Hugging Face account and save it at `<data>/models/make_it_animatable/weights/bones.fbx`. It needs an NVIDIA GPU with 8 GB or more.

List the recipes and read their licence notes:

```
backend/venv/bin/python backend/adapters/byo/loader.py recipes
```

Install one into `<data>/models/byo/<id>/` (`<id>` is `make_it_animatable`, `unirig`, `skintokens`, `magicarticulate` or `puppeteer`):

```
backend/venv/bin/python backend/adapters/byo/loader.py install <id> --accept-license --accept-conflicts
```

The command refuses without `--accept-license`, and refuses without `--accept-conflicts` for a recipe with a conflict note (the Michelangelo four have one; for `make_it_animatable` use `--accept-license` alone). It copies the recipe's adapter and manifest and writes a recipe.json file with your acknowledgement. Add `--force` to replace the recipe files of an earlier install; downloaded code and weights are kept. It downloads nothing.

The service rescans the folder whenever the model list is read, so the model appears in the AI rigging panel with the kind Own without a restart. The code and weights are fetched from there with Install, which shows the licences again and asks for consent a second time. Downloads need Local only turned off.

Download sizes (from the manifests): Make-It-Animatable about 2.3 GB plus the Python packages, UniRig about 5.8 GB, SkinTokens about 1.6 GB, MagicArticulate about 8.3 GB, Puppeteer about 11.3 GB with skinning or 8.3 GB for the skeleton only. Each model has its own hardware needs, for example SkinTokens asks for an NVIDIA GPU with at least 14 GB.

Read `backend/adapters/LICENCES.md` before accepting. It records the review of each repository, checkpoint and training set, and what could not be confirmed. It is an engineering reading of primary sources, not legal advice.

## Your own tool

Any command-line rigger can be wired in the same way:

```
backend/venv/bin/python backend/adapters/byo/loader.py init my_rigger --task skeleton+skin --command /path/to/tool --input {mesh} --output {out_dir}/rig.glb
backend/venv/bin/python backend/adapters/byo/loader.py check my_rigger
backend/venv/bin/python backend/adapters/byo/loader.py list
```

`init` writes a manifest and adapter into `<data>/models/byo/my_rigger/`. Edit the manifest (`backend/adapters/byo/manifest.template.json` documents each field). The tool gets the mesh as a GLB and writes either a GLB with a skin or a result.json file with joints and weight rows. It may print `PROGRESS <0 to 1> <text>` lines. A BYO adapter must not ask FormRig to download anything: install the tool yourself. `check` validates the folder and runs a describe and probe round trip. A tool with a licence worth recording can list it in `licence_notes` (severity `info`, `warn` or `conflict`).

## Run a model

1. Open the Skeleton tab and the AI rigging section.
2. Pick a model. The detail shows its kind, task, licence, size and the reasons it can or cannot run.
3. Install if it needs a download, and accept the licence dialog. A licence conflict needs a separate tick before Accept is enabled.
4. Set the model's options and press Run. Progress shows the stage; Cancel stops the job.
5. The result is stored as a candidate.

A joint list or a rigged GLB from a model is read as the candidate. When a model returns a skeleton only, FormRig runs its own voxel bind. If a vendor re-meshed the model, weights are not transferred (not done).

## Candidates

| Action | Effect |
| --- | --- |
| Apply | replace the skeleton and skin with the candidate. Weights are summed per joint, normalised, pruned at 0.01, capped to 4 or 8 influences, and the canonical joint map is stored. One undo step |
| Compare | per limb: largest weight difference, mean difference, dominant-joint agreement; and the Quick quality scores of both |
| Blend | mix chosen limbs of the candidate (or a fresh geometric bind) into the live weights, with a soft border and an Amount from 0 to 1. One undo step; locked joints keep their weights |
| Remove | delete the candidate |

Keep the current weights as a candidate before you rebind, to blend them back later. At most 8 candidates are stored, for the session only. A candidate holds one mesh.
