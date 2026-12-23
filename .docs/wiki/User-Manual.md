# FormRig User Manual

This manual is for the person rigging characters in FormRig v0.23.0. It explains every part of the window in the words the app shows, and walks through the common jobs step by step. You do not need to read code or run commands to use it, except where a page says so.

## How the manual is organised

The rigging chapters follow the order of a normal session, one page per area of the app. The Manual pages cover what every session shares: the menus and commands, the preferences, the Assistant and agents, and Android.

| Area | Page |
| --- | --- |
| The window, Home, keyboard shortcuts, file formats, undo | [Interface and files](Interface-and-Files) |
| Every menu, menu item, rail button, inspector tab and the command palette | [Manual: Menus and commands](Manual-Menus-and-Commands) |
| Every preference, section by section | [Manual: Preferences](Manual-Preferences) |
| The Assistant, the agent dock and outside agents | [Manual: Assistant and agents](Manual-Assistant-and-Agents) |
| Phones, tablets, Chromebooks and DeX | [Manual: Android and touch](Manual-Android-and-Touch) |
| Finding and fixing mesh problems (Check tab) | [Check](Check) |
| Placing or guessing markers | [Markers](Markers) |
| Building and editing the skeleton (Skeleton tab) | [Skeleton](Skeleton) |
| Binding the skin, the quality report, painting weights (Skin tab) | [Skin and weights](Skin-and-Weights), [Weight tools](Weight-Tools) |
| Animator controls and posing (Controls tab) | [Controls](Controls), [Advanced limbs](Advanced-Limbs) |
| Twist joints, correctives, drivers, live deform | [Deform](Deform), [Live deform preview](Live-Deform-Preview) |
| Quadrupeds, birds, tentacles, machines, props | [Creatures](Creatures) |
| The face rig, shapes and expressions, face controls and eye motion, lip sync (Face tab) | [Face](Face), [Shapes](Shapes), [Face controls and eyes](Face-Controls-and-Eyes), [Lip sync](Lip-Sync) |
| Hair, tails and cloth that follow the body | [Secondary motion](Secondary-Motion) |
| Adopting a rig made elsewhere | [Convert](Convert) |
| Moving animation onto your character (clip strip) | [Retarget](Retarget), [Motion library](Motion-Library) |
| Exporting for game engines and other tools (Export tab) | [Export profiles](Export-Profiles), [Game export](Game-Export) |
| Sending to and receiving from other apps | [GoF](GoF) |
| AI rigging models and your own recipes | [AI models](AI-Models) |
| Local only, keys and the network | [Cloud and Local only](Cloud-and-Local-Only) |
| When something goes wrong | [Troubleshooting](Troubleshooting) |

## Common tasks

**Rig a humanoid from a model.**

1. File > Import Character... (Ctrl or Cmd+I) and pick a GLB, glTF, FBX, OBJ, STL, PLY or VRM file, or drop the file on the window.
2. Open the Check tab and fix what it reports. See [Check](Check).
3. Choose Markers on the rail (or Rig > Markers), place the markers or let FormRig guess them, then build the skeleton in the Skeleton tab.
4. In the Skin tab, bind and read the quality report; choose Paint weights on the rail to touch up.
5. Add controls in the Controls tab and pose to test.
6. File > Save (Ctrl or Cmd+S) keeps a `.frig` project.

**Start from a template.** Home > Start lists eight New rig templates: Humanoid, Humanoid with face, Quadruped, Bird, Multi-leg, Tentacle, Prop and Mechanical.

**Export for a game engine.** Open the Export tab, pick a profile (Unity, Unreal, Godot, VRChat and more) and export, or use File > Export GLB..., Export glTF..., Export VRM... or Export BVH.... See [Export profiles](Export-Profiles).

**Send to another app.** File > Send to... lists formcraft, formfabric, formsurface, Blender, Unity, Unreal and Any app. See [GoF](GoF).

**Put a motion on your character.** Load a clip in the clip strip under the viewport and retarget it. See [Retarget](Retarget). For walks, runs, idles, sits and talks without a file of your own, open Motion library in the same strip; see [Motion library](Motion-Library).

**Ask the Assistant to do it.** Turn the Assistant on in Preferences > Providers, then Window > Assistant and describe the job in words. See [Manual: Assistant and agents](Manual-Assistant-and-Agents).

## Desktop and browser

The desktop app (macOS, Windows, Linux) and the window run from source in a browser are the same program. Differences: on Linux and Windows FormRig draws its own titlebar with the menus; on macOS the menus are in the menu bar at the top of the screen; on Linux, View > Use the Desktop's Titlebar (next start) gives the titlebar back to the desktop. Saving in the desktop app opens the system's save dialog.

## Related

[Getting started](Getting-Started) · [Home](Home)
