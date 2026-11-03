# Shapes

The shapes section of the Face tab makes blendshapes for a head and lets you edit them. It needs the face parts and landmarks from [Face](Face).

## Generate

Generate fits a bundled face template (ICT-FaceKit Light, MIT) to your head by non-rigid ICP, then carries each template expression onto your mesh. It writes:

- the ARKit blendshapes, 51 from the template (`browInnerUp` and `cheekPuff` are sums of the left and right shapes) and `tongueOut` when the head has a tongue part or you ask for an empty one;
- extension shapes with an `ext_` prefix and viseme shapes;
- the 18 VRM expression presets and 15 visemes (`viseme_sil`, `PP`, `FF`, `TH`, `DD`, `kk`, `CH`, `SS`, `nn`, `RR`, `aa`, `E`, `I`, `O`, `U`).

On an MPFB2 head the fit takes about 23 seconds and reaches an rms error of about 1 mm. The fit is cached while you work and rebuilt on demand. Blinks snap the lid rim to the eye-corner line so the eye closes; the lips seal in the mouth-close shape. Regenerating replaces the preset and viseme entries and keeps custom ones. Generating shapes for a model with a separate tongue mesh gives `tongueOut` real motion. Without one, `tongueOut` is left out by default. The Tongue choice is Automatic, Leave out, Empty shape or Synthesise a tongue; pick Empty shape for a tool that insists on all 52 names.

### Synthesised tongue

Synthesise a tongue needs the four tongue joints, so build the face at the Standard or Rich tier first. It adds a mesh `tongue_synth` (a tapered closed tube, 6 rings of 8, 50 vertices and 96 triangles) as a part with the tongue role, weighted along the four tongue joints, with its own material, and a `tongueOut` shape on it (the tip moves forward 0.55 mouth widths and droops 15 percent). A custom VRM expression `tongueOut` binds it. On Michelle it is 81.1 mm long and 30.2 mm wide, the tip travels 39.6 mm, and a three-vrm viewer moves it the same 39.6 mm. Without tongue joints the run warns that the tongue was not synthesised and leaves it out. The result card shows Tongue as Synthesised.

### Fitting the lower face

The fit also sees skin below the chin. When the skin weighted to the head stops less than half an eye distance under the chin (Michelle), the fit takes skin up to one eye distance under the chin and within one eye distance of the midline. Those vertices steer the template and never receive a shape delta; the result card shows them as Neck (143 on Michelle). jawOpen on Michelle now reaches the chin, about 30 mm at heights of 1.34 to 1.39 m where it moved 4 mm and nothing below 1.35 m before, so Hybrid works there: with automatic landmarks it is accepted at R2 0.724, 7.66 degrees and an arc error of 0.77 mm.

### Profile: Shapes or Hybrid

Shapes (default) writes every motion as a full shape and leaves the jaw bone at rest. Hybrid needs the face rig from [Face](Face): the jaw bone opens by an angle fitted to the generated `jawOpen`, and a small shape `corr_jawOpen` carries only what the bone cannot do, so one motion is never driven twice (the full `jawOpen` is not written in Hybrid). The Jaw angle limit (deg) caps the search (default 40). The jaw is accepted when it explains at least 60 percent of the motion (R2 0.6) and the lip arc stays within 1 percent of the mouth width at half way; if not, the channel stays a full shape and the card says why. The result card shows Driver, Angle, Fit, Arc error, Tongue and Eye look, with the engine's reason underneath. Turn with the jaw (on by default, Hybrid only) re-rotates the lower face shapes: every shape with at least half its motion on jaw weighted vertices, and mouthClose, is stored as the motion with the jaw's turn taken out, so the shape and the bone do not add the jaw twice. The manifest marks them `jaw_rotated` with the angle. On Michelle 21 shapes were turned; with mouthClose and jawOpen both at 1 the lips end 6.05 mm apart where a plain stored set leaves 10.22 mm (neutral gap 5.98 mm). The card adds Neck, Turned, Seal and Plain rows. Turn it off to keep the plain shapes. A VRM export undoes the turn, since it uses the shapes version. Generate again with Shapes and replace to go back. Lip sync needs the Shapes profile, and a VRM export of a Hybrid document writes the shapes version so VRM viewers never see two drivers.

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
- The synthesised tongue is a plain tube, not a modelled tongue, and has no texture.
- In Hybrid the turn with the jaw is fitted on one mesh with a mouth slit; check the seal on other heads.
