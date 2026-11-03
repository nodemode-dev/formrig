# Licence review of the local rigging models

Review date: 2026-11-02. Method: shallow `git clone` of each upstream repository at the pinned commit, reading the LICENSE files and source headers there, plus the Hugging Face API (`/api/models/<id>`, `cardData.license`) and the raw model cards. No checkpoint was downloaded. This is an engineering reading of primary sources, not legal advice. Anything marked "not stated" or "unconfirmed" could not be read from a primary source.

Hardware and unit facts come from each repository README at the pinned commit. Every adapter here is our own thin wrapper: no upstream code, weights or GPL text is stored in the FormRig repo. The code and weights are fetched only after the user's consent into `<data dir>/models/<id>/`, each in its own venv.

## Built in and recipes (v0.8.0)

- Built in: stub and the cloud adapters (Tripo, Meshy, Anything World). Only these folders sit directly in `backend/adapters/` and are discovered as built-ins. Make-It-Animatable left the built-ins in v0.13.0 (owner question 18) and is a recipe: its environment installs `bpy` (GPL-3.0), which FormRig's installer no longer does by itself, it needs a gated file the user fetches, and it failed to install on every machine until the manifest gained `source_builds` for `fvcore` and `iopath`.
- Recipes: Make-It-Animatable, UniRig, SkinTokens, MagicArticulate and Puppeteer are not built in. Their adapter and manifest are kept as documented recipes in `backend/adapters/byo/recipes/<id>/` and are never discovered from there. The user installs one into `<data dir>/models/byo/<id>/` with `python backend/adapters/byo/loader.py install <id> --accept-license --accept-conflicts`. The command prints every licence note first, refuses to copy anything without `--accept-license`, and refuses without `--accept-conflicts` when the recipe carries a `conflict` note (all four do). The acknowledgement is stored in `recipe.json` beside the installed adapter. The code and weights are then fetched by the Models panel, which asks for the same consent again before downloading anything.
- The licence findings below are unchanged and apply to the recipes exactly as they applied to the old built-in adapters.

## Summary

| Model | Code licence | Weights licence | Michelangelo | Other conflicts | Verdict |
| --- | --- | --- | --- | --- | --- |
| UniRig | MIT (LICENSE) | MIT (HF card) | code vendored in the repo, headers say GPL-3.0 | none beyond that | consent plus extra acceptance (conflict) |
| SkinTokens | MIT (LICENSE) | MIT (HF card) | code vendored in the repo, no per-file licence header | Qwen3-0.6B config (Apache-2.0); VRoid Hub data | consent plus extra acceptance (conflict) |
| MagicArticulate | Apache-2.0 (LICENSE) | Apache-2.0 (HF card) | GPL-3.0 code fork fetched as a git submodule; LGPL-3.0 checkpoint downloaded | OPT-350m config (licence "other") | consent plus extra acceptance (conflict) |
| Puppeteer | Apache-2.0 (LICENSE) | Apache-2.0 (HF card) | same as MagicArticulate | PartField (NVIDIA licence, non-commercial only) for skinning | consent plus extra acceptance (conflict), skeleton-only mode never loads PartField |
| Make-It-Animatable | MIT (LICENSE) | Apache-2.0 (HF card) | not used | gated Mixamo template file; Auto-Rig Pro (GPL-3.0 fork) is a submodule we do not fetch; Mixamo-derived training data | consent plus warnings, no Michelangelo conflict |

## Michelangelo (the hazard)

- Upstream repository `NeuralCarver/Michelangelo`, commit `6d83b0bacef92715dd5179d45647ed9a3d39bc95`.
  - `LICENSE` is the GNU GPL version 3 (674 lines, first lines "GNU GENERAL PUBLIC LICENSE Version 3, 29 June 2007"). `README.md` line 112: "This code is distributed under an GPL-3.0 license". Source: https://raw.githubusercontent.com/NeuralCarver/Michelangelo/main/LICENSE
- Hugging Face model `Maikou/Michelangelo`, sha `8a69a699a63f6876b2948b2d771f136bb7d5c066`. API `cardData.license` is `lgpl-3.0`, and the card front matter reads `license: lgpl-3.0`. Source: https://huggingface.co/api/models/Maikou/Michelangelo
- The code (GPL-3.0) and the checkpoint card (LGPL-3.0) disagree. The checkpoint `checkpoints/aligned_shape_latents/shapevae-256.ckpt` is 3,934,164,973 bytes, sha256 `0391b81c36240e8f766fedf4265df599884193a5ef65354525074b9a00887454`.
- Training data of Michelangelo: neither the GitHub README nor the HF card names it (grep for shapenet, objaverse, dataset, trained returned nothing in either). Not stated.

### Where Michelangelo code or weights land, with file evidence

| Model | Code | Weights | Evidence |
| --- | --- | --- | --- |
| UniRig | Vendored inside the UniRig repo as `src/model/michelangelo/` (`__init__.py`, `get_model.py`, `models/modules/{__init__,transformer_blocks,checkpoint,embedder}.py`, `models/__init__.py`, `models/tsal/{__init__,tsal_base,sal_perceiver}.py`). Each file header reads "This file is derived from https://github.com/NeuralCarver/Michelangelo", "Copyright (c) ... Michelangelo original authors" and then the GPL v3 notice ("either version 3 of the License, or (at your option) any later version"). `src/model/michelangelo/LICENSE` is the GPL-3.0 text. The repo root LICENSE says MIT, so the repo is internally inconsistent. | No separate Michelangelo checkpoint is downloaded. The encoder (`ShapeAsLatentPerceiverEncoder`, `AlignedShapeLatentPerceiver`) is trained inside the UniRig checkpoints (`configs/model/unirig_ar_350m_1024_81920_float32.yaml` and `unirig_skin.yaml` set `__target__: michelangelo_encoder`). Whether the UniRig weights are a derivative of Michelangelo weights is not stated. | `grep -rIl "GNU General Public"` over the clone lists the 10 headed files and the LICENSE; `UniRig/README.md` line 426 credits Michelangelo "for shape encoder implementation". |
| SkinTokens | Vendored as `src/model/michelangelo/` (15 files: `get_model.py`, `models/modules/{distributions,transformer_blocks,checkpoint,embedder}.py`, `models/tsal/{tsal_base,sal_perceiver,loss}.py`, `utils/{misc,eval}.py` and package inits). These files carry no licence header (`grep -rIL "GNU General"` lists all 15), but they keep Michelangelo's module and class names (`AlignedShapeLatentPerceiver`, `ShapeAsLatentPerceiverEncoder`), and the README acknowledges Michelangelo as the "3D shape encoder". Derivation is likely, licence status unconfirmed. | None separate. The encoder is inside `grpo_1400.ckpt` / `last.ckpt`. | `SkinTokens/src/model/parse_encoder.py` lines 4-7 import it; `SkinTokens/README.md` line 144. |
| MagicArticulate | Not vendored. `.gitmodules` points `third_partys/Michelangelo` at `https://github.com/ChaoyueSong/Michelangelo/` (pinned commit `c88949f294fffccf40b191357ce669cae8694fd9`). That fork has a GPL-3.0 `LICENSE` and a README line "distributed under an GPL-3.0 license". `skeleton_models/skeletongen.py` line 17 does `from third_partys.Michelangelo.encode import load_model`, so the GPL code is imported at run time. In the plain clone the submodule folder is empty. | Downloaded: `download.py` fetches `Maikou/Michelangelo` file `checkpoints/aligned_shape_latents/shapevae-256.ckpt` (LGPL-3.0 per card) into `third_partys/Michelangelo`. | `MagicArticulate/.gitmodules`, `download.py`, `README.md` line 106. |
| Puppeteer | Not vendored. `.gitmodules` lists two submodules `skeleton/third_partys/Michelangelo` and `third_partys/Michelangelo`, both `ChaoyueSong/Michelangelo` at `c88949f294fffccf40b191357ce669cae8694fd9` (GPL-3.0). `skeleton/skeleton_models/skeletongen.py` line 17 and `skinning/skinning_models/models.py` line 20 import `third_partys.Michelangelo.encode`. | Downloaded: `skeleton/download.py` fetches the same `shapevae-256.ckpt` (LGPL-3.0). | `Puppeteer/.gitmodules`, `skeleton/download.py`. |
| Make-It-Animatable | Not used. Its encoder is 3DShape2VecSet style (`models_ae.py`, README acknowledges `1zb/3DShape2VecSet`). | The AE checkpoints are only needed for training. | `Make-It-Animatable/README.md`. |

Handling in FormRig:

- All four affected manifests carry a `licence_notes` entry with severity `conflict` naming Michelangelo, so the consent dialog demands an extra acceptance.
- For MagicArticulate and Puppeteer the GPL fork is listed as a separate download entry (a commit-pinned tarball) with `licence_spdx: GPL-3.0-only` and the checkpoint is listed as `LGPL-3.0`, so each licence is shown before anything is fetched.
- Separate-process, user-installed use is the only supported mode. Nothing here links Michelangelo into FormRig, and FormRig never redistributes it.

## UniRig

- Repository `VAST-AI-Research/UniRig`, commit `6793c6640ff01c8fb389f3993434124bb43d2933`.
- Code licence: MIT, "Copyright (c) 2025 VAST-AI-Research and contributors" (`LICENSE`, 21 lines). Exception: the vendored Michelangelo files (section above) are headed GPL-3.0.
- Weights: HF `VAST-AI/UniRig`, sha `36842e2b5947e9e60f89275b83208c8e74071c63`, `cardData.license` = `mit`. Used files: `skeleton/articulation-xl_quantization_256/model.ckpt` (1,439,617,174 bytes), `skin/articulation-xl/model.ckpt` (4,375,464,854 bytes). Card: only the Articulation-XL2.0 checkpoints are released; Rig-XL / VRoid checkpoints are "coming soon". Source: https://huggingface.co/api/models/VAST-AI/UniRig
- Training data: Articulation-XL2.0 (`dataset:Seed3D/Articulation-XL2.0` tag; dataset licence `cc-by-4.0` per https://huggingface.co/api/datasets/Seed3D/Articulation-XL2.0). The UniRig README says that "aside from vroid, all models are selected from Objaverse", whose objects carry individual licences. The dataset's CC-BY label does not settle those upstream object licences.
- Hardware (README): Python 3.11, PyTorch >= 2.3.1, spconv, torch_scatter, torch_cluster, flash_attn possible, `bpy==4.2` in requirements; the task YAMLs set `accelerator: gpu`. README line 394: "For generation: CUDA-enabled GPU with at least 8GB VRAM".
- Verdict: permissive on paper; conflict because of the GPL-headed vendored encoder.

## SkinTokens (TokenRig)

- Repository `VAST-AI-Research/SkinTokens`, commit `273b691d35989d71cd17ff2895fdc735097b92d1`.
- Code: MIT, "Copyright (c) 2025 VAST-AI-Research" (`LICENSE`, README "licensed under the MIT License"). Exception: vendored Michelangelo files (above).
- Weights: HF `VAST-AI/SkinTokens`, sha `79736cad0fd84de384d5eede659b4ebd24effe33`, `cardData.license` = `mit`. Files: `experiments/articulation_xl_quantization_256_token_4/grpo_1400.ckpt` (1,131,603,979 bytes), `experiments/skin_vae_2_10_32768/last.ckpt` (487,311,745 bytes). Source: https://huggingface.co/api/models/VAST-AI/SkinTokens
- Also fetched by `download.py`: the config and tokenizer files of `Qwen/Qwen3-0.6B` (sha `c1899de289a04d12100db370d81485cdf75e47ca`, `license` = `apache-2.0`); the weights `model.safetensors` are skipped by `ignore_patterns`. Only `config.json` is read (`AutoConfig.from_pretrained` in `src/model/tokenrig.py` line 104).
- Training data (card): ArticulationXL 2.0 (70%), VRoid Hub (20%), ModelsResource (10%). The card says the processed splits "will be released separately". VRoid Hub and ModelsResource licence terms were not reviewed: unconfirmed.
- Hardware (README): NVIDIA GPU with at least 14 GB, CUDA Toolkit >= 12.1, Python >= 3.11, torch 2.7.0 cu128, flash-attn.
- Verdict: the best permissive candidate; conflict note because of the unlabelled but evidently derived vendored encoder, and warn notes for data provenance.

## MagicArticulate

- Repository `Seed3D/MagicArticulate`, commit `de2172d8bc688ff838506a35e29a9d0b30edc10b`.
- Code: Apache-2.0 (`LICENSE`, 201 lines; `demo.py` header "Copyright (c) 2025 Bytedance Ltd. and/or its affiliates ... Apache License, Version 2.0").
- Weights: HF `Seed3D/MagicArticulate`, sha `6168654de575f68be1047318ba90ce2e4e64419d`, `cardData.license` = `apache-2.0`. Files: `skeleton_ckpt/checkpoint_trainonv2_hier.pth` and `..._spatial.pth`, each 4,400,581,006 bytes. Skeleton generation only; the repo has no skinning inference. Source: https://huggingface.co/api/models/Seed3D/MagicArticulate
- Needs: Michelangelo (above) and the config of `facebook/opt-350m` (`ShapeOPTConfig.from_pretrained(args.llm)`; the model itself is `from_config`, so no OPT weights are used). `facebook/opt-350m` card licence is `other` (sha `08ab08cc4b72ff5593870b5d527cf4230323703c`), only `config.json` is fetched.
- Training data: Articulation-XL2.0, `cc-by-4.0` label, "filtered from Objaverse-XL" whose objects have individual licences (README, https://raw.githubusercontent.com/allenai/objaverse-xl/main/README.md).
- Hardware: README "4.6 GB of VRAM and 1-2 s per inference"; Python 3.10.13, torch 2.1.1 cu118, flash-attn 2.6.3 (CUDA only; the model hard-codes `flash_attention_2` in `skeleton_models/skeletongen.py` line 53 and `demo.py` calls `.cuda()`).
- Verdict: permissive on paper; conflict because of Michelangelo.

## Puppeteer

- Repository `Seed3D/Puppeteer`, commit `1c0f9fc6ad209667a0ec5ceac9b59964938a8b51`.
- Code: Apache-2.0 (`LICENSE`).
- Weights: HF `Seed3D/Puppeteer`, sha `d83b1b73cd2e1507968d3eade2d6314082c82763`, `cardData.license` = `apache-2.0`. Used: `skeleton_ckpts/puppeteer_skeleton_w_diverse_pose.pth` (4,399,390,278 bytes), `skinning_ckpts/puppeteer_skin_w_diverse_pose_depth1.pth` (1,701,065,999 bytes). Source: https://huggingface.co/api/models/Seed3D/Puppeteer
- Skinning needs PartField: `skinning/skinning_models/models.py` line 21 `from third_partys.PartField.encode import partfield`; submodule `skinning/third_partys/PartField` = `ChaoyueSong/PartField` commit `9bdf4770bef0163e277ee8fd85644642ab6f6b2b`, whose LICENSE is the "NVIDIA License": section 3.3 "Use Limitation. The Work and any derivative works thereof only may be used or intended for use non-commercially ... 'non-commercially' means for non-commercial research and educational purposes only." The upstream `nv-tlabs/PartField` (commit `373025dbd283bb44cc4a6dc78c99994dbc91de32`) carries the same text. The checkpoint `mikaelaangel/partfield-ckpt/model_objaverse.ckpt` (1,243,631,761 bytes, sha256 `463efc8a3afd3913142aa025e0125c00f16ef452b8de6a132ebe32bbe7877ee4`) ships the same NVIDIA LICENSE file and has no `license` field in the API; its README says a PartNet-trained variant could not be released "due to licensing restrictions". This is a conflict with commercial use, independent of Michelangelo.
- The skeleton stage needs only Michelangelo. The adapter therefore offers `skin: false` (skeleton only), which never loads PartField at run time. The installer still downloads the PartField entries listed in the manifest, because one manifest is one install; the consent dialog shows them with their NVIDIA licence and the conflict note.
- Training data: Articulation-XL2.0 including its diverse-pose subset (same caveats as above).
- Hardware: Python 3.10.13, torch 2.1.1 cu118, flash-attn 2.6.3, torch-scatter, pytorch3d wheel for cu118 (Linux). README VRAM: skeleton "4.6 GB", skinning "4.2 GB". Skinning is launched through `torchrun` and uses `--device cuda`.
- Verdict: conflict (Michelangelo, and PartField non-commercial for the skin stage).

## Make-It-Animatable (MIA)

- Repository `jasongzy/Make-It-Animatable`, commit `8fb51382ff6da556cdb95cc03a48200603f3a493` (branch `main`, the v1 line; a `v2` branch exists at `bbd8b158d88879c310ad130f9b25056935d221e9` and is not used).
- Code: MIT, "Copyright (c) 2025 Zhiyang Guo" (`LICENSE`).
- Weights: HF `jasongzy/Make-It-Animatable`, sha `ca0daf6cb164f939e77bf32667513fc7558d5f98`, `cardData.license` = `apache-2.0`, dataset tag `jasongzy/Mixamo`. Used files under `output/best/new/`: `bw.pth` (424,693,698 bytes), `bw_normal.pth` (429,008,352), `joints.pth` (525,833,771), `joints_coarse.pth` (424,706,373), `pose.pth` (525,848,433). Source: https://huggingface.co/api/models/jasongzy/Make-It-Animatable
- Gated template file: importing `util/dataset_mixamo.py` runs `KINEMATIC_TREE = get_kinematic_tree(TEMPLATE_PATH, BONES_IDX_DICT)` with `TEMPLATE_PATH = data/Mixamo/bones.fbx` (line 410-411), and fails an assert if the file is missing. That file comes from the dataset `jasongzy/Mixamo` (README: `hf download jasongzy/Mixamo --include 'bones*.fbx'`), which the API reports as `gated: "auto"` with no licence field. The user must accept the gate with their own Hugging Face account. The installer cannot fetch it (no token handling), so the adapter looks for it at `<model dir>/weights/bones.fbx` and says so in its probe.
- Training data: Adobe Mixamo characters and animations (README acknowledgement and "Differences to Paper": some RaBit 3DBiCar samples rigged by Mixamo). Mixamo terms were not reviewed here. The output skeleton uses Mixamo bone names with the `mixamorig:` prefix; the adapter reports them as the model produced them and the host maps them through `canonical_map`.
- Submodules: `.gitmodules` lists `util/auto_rig_pro` (`jasongzy/auto_rig_pro`, commit `0f68e2405be1be20cc3b0de428ee2216c6673190`, a copy of the Auto-Rig Pro add-on whose LICENSE.txt says the source is GPL-3.0 and assets are royalty free / CC0) and `util/3dgs-render-blender-addon`. The adapter does not fetch submodules and never calls `util.blender_utils.enable_arp`, which is only used for the optional animation retargeting export. FormRig's clean-room rule forbids using Auto-Rig Pro material.
- Hardware: Python 3.11, torch 2.1.2 cu121, torch-cluster, pytorch3d 0.7.7, `bpy==4.3.0`. Its demo picks `cuda` else `cpu` (`app.py` `init_models`), but CPU speed and correctness are unverified; the manifest marks CPU off.
- Scope: humanoid only, fixed Mixamo-style template skeleton.
- Verdict: permissive on paper, with warn notes (Mixamo-derived data, gated template, Auto-Rig Pro submodule not used). No Michelangelo conflict.

## What the consent dialog must show

1. Code licence and each weight licence from the manifests (all SPDX strings above).
2. Every `conflict` note and an extra explicit acceptance, recorded by the host in `consent.json`.
3. Download size: UniRig about 5.8 GB, SkinTokens about 1.6 GB, MagicArticulate about 8.3 GB (hier checkpoint 4.4 GB plus Michelangelo 3.9 GB), Puppeteer about 11.3 GB with skinning (4.4 + 1.7 + 3.9 + PartField 1.2) or 8.3 GB skeleton only, Make-It-Animatable about 2.3 GB.

## Unconfirmed items

- Whether UniRig or SkinTokens checkpoints inherit Michelangelo obligations beyond the vendored source files.
- Licences of VRoid Hub, ModelsResource and Mixamo training data.
- Whether Objaverse object licences constrain use of Articulation-XL2.0 weights.
- Michelangelo training data.
- The exact GitHub archive tarball hashes (codeload downloads are blocked on the build machine, so the tarball entries carry `sha256: null`, pinned by commit in the URL instead).
