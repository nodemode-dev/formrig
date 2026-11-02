# Shapes

The shapes section of the Face tab makes blendshapes for a head and lets you edit them. It needs the face parts and landmarks from [Face](Face).

## Generate

Generate fits a bundled face template (ICT-FaceKit Light, MIT) to your head by non-rigid ICP, then carries each template expression onto your mesh. It writes:

- the ARKit blendshapes, 51 from the template (`browInnerUp` and `cheekPuff` are sums of the left and right shapes) and `tongueOut` when the head has a tongue part or you ask for an empty one;
- extension shapes with an `ext_` prefix and viseme shapes;
- the 18 VRM expression presets and 15 visemes (`viseme_sil`, `PP`, `FF`, `TH`, `DD`, `kk`, `CH`, `SS`, `nn`, `RR`, `aa`, `E`, `I`, `O`, `U`).

On an MPFB2 head the fit takes about 23 seconds and reaches an rms error of about 1 mm. The fit is cached while you work and rebuilt on demand. Blinks snap the lid rim to the eye-corner line so the eye closes; the lips seal in the mouth-close shape. Regenerating replaces the preset and viseme entries and keeps custom ones. Generating shapes for a model with a separate tongue mesh gives `tongueOut` real motion. Without one, `tongueOut` is now left out by default (it used to be written as an empty shape). The Tongue choice is Automatic, Leave out or Empty shape; pick Empty shape for a tool that insists on all 52 names.

### Profile: Shapes or Hybrid

Shapes (default) writes every motion as a full shape and leaves the jaw bone at rest. Hybrid needs the face rig from [Face](Face): the jaw bone opens by an angle fitted to the generated `jawOpen`, and a small shape `corr_jawOpen` carries only what the bone cannot do, so one motion is never driven twice (the full `jawOpen` is not written in Hybrid). The Jaw angle limit (deg) caps the search (default 40). The jaw is accepted when it explains at least 60 percent of the motion (R2 0.6) and the lip arc stays within 1 percent of the mouth width at half way; if not, the channel stays a full shape and the card says why. The result card shows Driver, Angle, Fit, Arc error, Tongue and Eye look, with the engine's reason underneath. Generate again with Shapes and replace to go back. Lip sync needs the Shapes profile, and a VRM export of a Hybrid document writes the shapes version so VRM viewers never see two drivers.

### Eye look

Eye look set to Look shapes writes `lookUp`, `lookDown`, `lookLeft` and `lookRight`, which turn both eyeballs by the Look angle (deg), default 20, about their centres, with the lids following. They are bound in the VRM look presets, and the look-at type Look shapes in [Face](Face) uses them. It needs eyeball parts. With the Eye joints type, these shapes are not written into a VRM, so eyes are never driven twice.

## Use

Every shape has a live slider that previews in the viewport without an engine call. Expressions are groups of shape weights (and joint offsets, which are not previewed or baked). Presets and visemes are expressions; you can add custom ones.

## Edit

| Tool | Effect |
| --- | --- |
| Scale | multiply a shape's deltas, over the whole mesh or a region |
| Mirror | make the mirror image as a new shape (names with Left and Right pair automatically; otherwise you give a name) |
| Smooth | relax the deltas over the mesh, seams together |
| Reset | restore the shape as it was before its first edit (a bit-exact backup is kept) |
| Rename, Duplicate, Remove | rename updates drivers, correctives and expressions that use the shape; remove drops them |
| Bake expression | sum an expression's weights into one new shape per mesh |

Sculpt mode brushes: grab, push, smooth, erase, inflate, with radius, falloff, strength and mirror. Left button sculpts, middle or Alt+left orbits, Ctrl smooths, Shift digs (push and inflate), `[` and `]` resize, Escape cancels. Each stroke is one undo step. Shapes on a mesh with siblings in the same node keep equal target counts.

## QA

The QA summary lists, per shape, the largest delta, left and right symmetry error, leakage into other regions and the number of flipped triangles at weight 1. Flipped triangles are a proxy, not a self-intersection test.

## Limits

- Mirroring is approximate on meshes that are not exactly symmetric.
- Interpenetration shows up in QA as flipped triangles (mouth open is the worst case).
- Texture-dependent features (iris, skin) are not generated; textures are kept and exported but not painted.
- A synthesised tongue is not built, and in Hybrid the mouth-close and other shapes are not turned by the jaw.
