import importlib.util
import sys
import types
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]


def load(name, relative):
    spec = importlib.util.spec_from_file_location(name, REPO / relative)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class FakeTask:
    def __init__(self):
        self.imported_object_paths = []


class FakeAssetTools:
    def __init__(self, unreal):
        self.unreal = unreal

    def import_asset_tasks(self, tasks):
        for task in tasks:
            self.unreal.imported.append(task)
            if task.filename not in self.unreal.fail:
                task.imported_object_paths = [f"{task.destination_path}/{task.destination_name}"]


class FakeUnreal(types.ModuleType):
    def __init__(self):
        super().__init__("unreal")
        self.logs = []
        self.warnings = []
        self.imported = []
        self.fail = set()
        self.callbacks = {}
        self.next_handle = 1
        self.AssetImportTask = FakeTask
        self.AssetToolsHelpers = types.SimpleNamespace(get_asset_tools=lambda: FakeAssetTools(self))
        self.SkeletalMesh = type("SkeletalMesh", (), {})

    def log(self, message):
        self.logs.append(message)

    def log_warning(self, message):
        self.warnings.append(message)

    def register_slate_post_tick_callback(self, fn):
        handle = self.next_handle
        self.next_handle += 1
        self.callbacks[handle] = fn
        return handle

    def unregister_slate_post_tick_callback(self, handle):
        self.callbacks.pop(handle)


def load_gof(monkeypatch):
    fake = FakeUnreal()
    monkeypatch.setitem(sys.modules, "unreal", fake)
    module = load("rb04_formrig_gof", "integrations/unreal/Content/Python/formrig_gof.py")
    return module, fake
