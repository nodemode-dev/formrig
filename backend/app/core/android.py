from fastapi import HTTPException

from app.core import config

MODELS = ("AI rigging models and cloud rigging are not available in FormRig for Android: each model runs as a program of its own, "
          "and Android does not let an app start programs it downloads. Every rigging tool of FormRig's own engine works here.")
ADDONS = ("Add-ons are not available in FormRig for Android: they install and run programs of their own, which Android does not allow. "
          "Every rigging tool of FormRig's own engine works here.")
TERMINAL = ("FormRig for Android has no terminal of its own. Claude Code, Codex, OpenCode and Grok Build run in Termux: "
            "the Termux tab of the dock lists the ones it finds there.")


def refuse(message: str):
    def check() -> None:
        if config.is_android():
            raise HTTPException(status_code=501, detail=message)
    return check
