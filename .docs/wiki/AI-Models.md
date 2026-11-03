# AI models and bring-your-own recipes

FormRig can use a rigging model to propose a skeleton and skin weights. Models are optional. Their code and weights are never part of FormRig; they are downloaded after you accept their licences, into their own folder and their own Python environment, and they run in a separate process. Results arrive as candidates that you compare with the live rig before you apply or blend them.

## Built in

| Model | Kind | Task | Notes |
| --- | --- | --- | --- |
| Stub | local, no download | skeleton, optional nearest-bone weights | places a humanoid skeleton from the mesh; used to try the flow |
| Make-It-Animatable | local | humanoid skeleton and skin | code MIT, weights Apache-2.0. Trained on Mixamo data. Needs an NVIDIA GPU, and the gated `bones.fbx` template from the `jasongzy/Mixamo` dataset that you download with your own Hugging Face account and place at `<data>/models/make_it_animatable/weights/bones.fbx`. The panel shows this and the licence warnings before anything is fetched |
| Tripo, Meshy, Anything World | cloud | rigging service | your own key, Local only off. See [Cloud and Local only](Cloud-and-Local-Only) |

A model that cannot run here (for example, no NVIDIA GPU) says why and offers a cloud model or FormRig's own bind instead.

### On a machine without a GPU

Tried on a machine with no NVIDIA GPU:

- The list shows Make-It-Animatable and the four recipes as unable to run, with the reason "no NVIDIA GPU". Pressing Run answers that the model is unavailable and offers the cloud and geometric choices. The Install button does not check hardware, so it will start downloading several GB; read the reason before pressing it.
- The Stub model runs end to end: 0.9 s, 22 joints, 16,340 vertices bound by the voxel method, convention VRM, and apply works.
- The four recipes install their files with `loader.py install` (no download), refuse without the two consent flags and a second install without `--force`, and appear in the list as Own. The size shown before consent is 5,545.7 MB for UniRig.
- **Make-It-Animatable install does not complete, on any machine.** It creates its Python 3.11 environment and downloads the torch 2.1.2 CUDA 12.1 stack (about 2.4 GB), then stops at 32 percent with "pip failed: ... No matching distribution found for fvcore". `fvcore` (a dependency of PyTorch3D) and `iopath` ship only as source on PyPI, and the installer allows binary wheels only. The install never reaches the code fetch, the weights or the CUDA check. A `--no-binary fvcore` line in the manifest was considered; its dry run did not finish in 270 s and it is untested, so the manifest is unchanged. The card shows the error text clamped to three lines (full text on hover) and offers Install again. Until this is fixed, use a cloud model, FormRig's own bind, or a recipe you install yourself.

## Bring-your-own recipes

UniRig, SkinTokens, MagicArticulate and Puppeteer are not built in. All four use or vendor code from the Michelangelo shape encoder, whose code licence (GPL-3.0) and checkpoint card (LGPL-3.0) disagree; Puppeteer's skinning stage also needs PartField under a non-commercial licence. FormRig therefore does not offer them in the model list by default. It documents each as a recipe that you install yourself, and still shows every licence conflict first.

List the recipes and read their licence notes:

```
backend/venv/bin/python backend/adapters/byo/loader.py recipes
```

Install one into `<data>/models/byo/<id>/` (`<id>` is `unirig`, `skintokens`, `magicarticulate` or `puppeteer`):

```
backend/venv/bin/python backend/adapters/byo/loader.py install <id> --accept-license --accept-conflicts
```

The command refuses without `--accept-license`, and refuses without `--accept-conflicts` for a recipe with a conflict note (all four have one). It copies the recipe's adapter and manifest and writes `recipe.json` with your acknowledgement. Add `--force` to replace the recipe files of an earlier install; downloaded code and weights are kept. It downloads nothing.

The service rescans the folder whenever the model list is read, so the model appears in the AI rigging panel with the kind Own without a restart. The code and weights are fetched from there with Install, which shows the licences again and asks for consent a second time. Downloads need Local only turned off.

Download sizes (from the manifests): UniRig about 5.8 GB, SkinTokens about 1.6 GB, MagicArticulate about 8.3 GB, Puppeteer about 11.3 GB with skinning or 8.3 GB for the skeleton only. Each model has its own hardware needs, for example SkinTokens asks for an NVIDIA GPU with at least 14 GB.

Read `backend/adapters/LICENCES.md` before accepting. It records the review of each repository, checkpoint and training set, and what could not be confirmed. It is an engineering reading of primary sources, not legal advice.

## Your own tool

Any command-line rigger can be wired in the same way:

```
backend/venv/bin/python backend/adapters/byo/loader.py init my_rigger --task skeleton+skin --command /path/to/tool --input {mesh} --output {out_dir}/rig.glb
backend/venv/bin/python backend/adapters/byo/loader.py check my_rigger
backend/venv/bin/python backend/adapters/byo/loader.py list
```

`init` writes a manifest and adapter into `<data>/models/byo/my_rigger/`. Edit the manifest (`manifest.template.json` documents each field). The tool gets the mesh as a GLB and writes either a GLB with a skin or a `result.json` with joints and weight rows. It may print `PROGRESS <0 to 1> <text>` lines. A BYO adapter must not ask FormRig to download anything: install the tool yourself. `check` validates the folder and runs a describe and probe round trip. A tool with a licence worth recording can list it in `licence_notes` (severity `info`, `warn` or `conflict`).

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
