# Secondary motion

Spring chains make hair, tails, ears and cloth lag and swing behind the body. The Secondary motion section is at the bottom of the Controls tab. The behaviour follows the VRMC_springBone 1.0 specification, so the result exports to VRM and is what a VRM viewer will show.

## Make a chain

| From | Use for | Result |
| --- | --- | --- |
| Joints | joints that already exist | a chain from a root joint down the deepest branch, or to a named tip |
| A mesh part | a ponytail, a tail, a skirt as a separate piece | new joints along the part, with the part's skin weights blended onto them |

For a part, pick the mesh and component (the numbers match the Skin tab; a hair, tail or cloth part is preselected when found). The root end is the end of the part nearest the attach joint, which is the joint carrying most of the part's weight. Joints sit along the curve of the part, and weights blend along it, staying rigid within half a segment of the root. Remove deletes the chain; for a part chain it also removes the joints and hands their weights to the nearest surviving parent.

## Settings

Stiffness, drag, gravity power, gravity direction and hit radius are set per chain with sliders (the chain mean is shown; each release is one undo step). Units follow the VRM specification literally: stiffness and gravity are metres per second times the time step, so stiffness 1 on a 6 cm bone is a strong spring. Defaults: chains from joints use stiffness 1.0, drag 0.4 and no gravity; chains from a part use 0.6, 0.35 and gravity 0.25. If joints jitter a few degrees at rest, lower the stiffness.

## Colliders

Colliders are spheres or capsules on a joint, grouped into collider groups that a chain collides with. Auto colliders places capsules on the head, neck, spine joints and upper arms, sized from the skin vertices (low percentiles, so a capsule stays inside the skin). Hair, lash, brow, beard and fur meshes are ignored. Colliders can be shown as wires in the viewport.

## Preview

Live preview steps the simulation while you pose or play. It runs for 2.5 seconds after the last pose change, uses the wall clock for the time step (capped at 1/15 s), and keeps the chain state when you move a slider, so the motion does not reset. Reset forgets the state. The simulation state is not saved in the project.

## Export

VRM 1.0 and 0.x write the chains and colliders as spring bones. A chain is cut where a joint is not below the one before, a chain needs at least two joints, and chains may not share nodes. VRM 0.x writes one bone group per chain with the mean settings and turns capsules into rows of spheres.

The PhysBones parameter map is a heuristic table for VRChat (pull, spring, momentum, stiffness, gravity). Its numeric ranges are not documented by VRChat, so treat the values as a starting point.

## Limits

- Bone lines in the viewport do not follow spring joints in pose mode, only while a clip is active.
- Cloth and jiggle chains with more than a line of joints are not built.
- Per-chain collider group assignment in the window is not built.
