# Patents and deformers

FormRig deforms a character with linear blend, dual quaternion and delta mush skinning, and shows a stretch map. Before v0.10.0 the owner asked that the feature stay and that it must not violate a patent. This page says in plain words what was checked, what changed because of it, and the rules contributors must keep. It is engineering diligence, not legal advice: nothing here is a legal opinion, a clearance or a freedom-to-operate statement.

## What was checked

A research pass read the full claim text of the patents nearest to the deformers, from Google Patents records (the research note itself is kept in the planning sidecar, not in this repository). Each claim was compared step by step with what FormRig does in the engine (`native/crates/frg-drive` at the time; since 0.18.0 the same crate, unchanged, comes from the form3d pack, where these guardrails bind it too) and in the window (`frontend/src/workspace/deform`). Searches were by keyword and by assignee, so they are not exhaustive, and non-US patents were not covered.

| Patent | About | Finding |
| --- | --- | --- |
| Disney US9613456B2 | dual quaternion skinning with scale compensating and non-compensating joints and support joints | no claim reads: FormRig has no compensation classification, no parent compensation matrices, no support joint, and no sequential rigid and non-rigid phases |
| Disney US10262447B2 | a centre of rotation for each vertex, found from how similar skin weights are | no claim reads: FormRig computes no centres of rotation and no weight similarity |
| Pixar US10740968B2 | patch-based surface relaxation | claim 1 might read on classic delta mush, so delta mush was changed (below) |
| Baobab family and others | other skinning and rig topics | read, none reach FormRig |
| Dual quaternion skinning (Kavan) and the stretch map | plain method and a display only | no candidate claim found |

## Delta mush and Pixar claim 1

Claim 1 of the Pixar patent, in short: work out a relaxation offset for each vertex of one geometry and the matching vertex of another, then update the vertex from its own offset, the other offset, and a rotation that carries that offset into the first geometry's frame. Classic delta mush smooths the posed mesh every frame (a relaxation of the posed vertices), takes the difference to the rest mesh, and rotates it back, which has the same shape. The patent calls delta mush a traditional variant of Laplacian smoothing and lists the 2014 delta mush paper among the work cited, so there are open questions about what the claim means and whether it is valid. Those questions are for counsel.

While they are open, FormRig does not relax the posed mesh at all. Delta mush is evaluated directly, following Direct Delta Mush (Le and Lewis, ACM Transactions on Graphics 38(4), 2019). From the rest mesh only, a small smoothing matrix is computed per vertex and per bone. At run time those matrices are blended with the joints' matrices, which gives each vertex's smoothed position and a best-fit rotation for the stored rest detail. The neighbours of a posed vertex are never averaged. The same method is used in the engine (bakes, correctives, the quality of the preview comparison) and in the window, so the preview matches the bake.

The cost is honest: Direct Delta Mush approximates classic delta mush, it is not identical; Smoothing passes and Smoothing step become precompute settings, so changing one re-reads the preview data; and the data is large (see [Live deform preview](Live-Deform-Preview)).

## The four rules for dual quaternion skinning

These keep dual quaternion skinning clear of both Disney patents. They stand for every change to skinning, in the engine and in the window:

1. No per-joint classification as scale compensating or non-compensating, and no parent compensation matrix. The flag that says a joint is scaled stays a function of that joint's own skinning matrix.
2. No support joint that carries scale to its descendants, whether chosen by hand or automatically.
3. Linear blend and dual quaternion are evaluated in parallel from the same rest vertex and then mixed. Never apply a non-rigid phase to the mesh and then a rigid phase to the result. If a change seems to need sequential phases, stop and ask counsel first.
4. No centre of rotation per vertex found from the similarity of skin weights.

### The per-vertex blend mask

v0.12.0 adds a painted blend mask: a number from 0 to 1 on each vertex that says how much of the dual quaternion result to use. It is rule 3 made visible, not a new method. For each vertex, linear blend and dual quaternion are both evaluated from the same rest vertex, in parallel, and the output is `mix(linear, dual quaternion, m)`. Neither result is fed into the other. The mask is a number that a person paints; no code derives it from skin weights, so it is not rule 4's centre of rotation found from weight similarity, and no joint is classified or given a compensation matrix (rule 1) or a support joint (rule 2). A comment beside the mix in `frg-drive` records this. Mask 0 equals linear blend and mask 1 equals dual quaternion exactly, so a mask never changes what the two plain methods give.

Where the mask lives: the engine bake, the correctives and the live preview use it; GLB and glTF carry it in their extras; FBX and VRM do not, so those export plain weights and a baked pose. As everywhere on this page this is engineering diligence, not legal advice, and counsel has not read the mix. Any change near it (an auto mask, a per vertex pivot, phases run one after the other) needs the owner and counsel first.

The price of the four rules is visible and accepted: a scaled joint falls back to linear blend, so the candy-wrapper and volume loss return on scaled joints.

## What counsel has not seen

- Whether the Direct Delta Mush route avoids Pixar claim 1 literally and by equivalents. The smoothed posed position still plays a part that a patent holder could call a relaxed vertex, though it is computed from bone matrices. Also the claim's construction, its validity over the 2014 paper, and any continuation or foreign counterpart.
- A claim-language and classification search (G06T13/40, G06T17/20, G06T19/20) in the European, US and WIPO databases, which could not be reached, and non-US coverage for every patent above.
- Disney US9613456B2: that FormRig's per-bone "is this joint scaled" flag and the mix with linear blend stay outside the claim, and the status of the patent after its 2024 fee event.
- Disney and other hits that only mention dual quaternion skinning in passing, and the US counterpart of EP3454302B1.
- Whether a painted per vertex mix of the two results sits outside Disney US9613456B2 and US10262447B2; the mix was built to the rules above, not reviewed.
- Whether an open-source distributor's position differs from a user's.
- The licence of Kavan's dual quaternion code gives no patent statement.

## For contributors

Before you change delta mush, dual quaternion, the correctives that use them, or the pack that feeds the preview, read this page and the HASHOUT_LOG of `native/` and `frontend/` for v0.10.0. Any change near these rules needs the owner and counsel first. The same rules are in `CLAUDE.md`.

See also [Deform](Deform) and [Live deform preview](Live-Deform-Preview).
