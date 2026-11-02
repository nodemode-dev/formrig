# SPDX-License-Identifier: Apache-2.0
# The Unreal Editor runs init_unreal.py from a project's Content/Python folder when it opens, so copying this folder
# into a project starts FormRig's GoF receiver. If the project already has an init_unreal.py, add these two lines to it.
import formrig_gof

formrig_gof.start()
