import { EngineError } from '../engine/service';
import type { Command, Commands } from '../ui/commands';
import { askSaveChanges, confirmAction, promptName } from '../ui/dialogs';
import { t } from '../ui/i18n';
import type { Prefs } from '../ui/prefs';
import { openReturn, takeReceived } from '../workspace/gof/api';
import type { EngineApi } from './deps';
import { MODEL_EXT, MOTION_EXT, PROJECT_EXT, exportFolder, nativeDialogs, pickBrowserFile, pickOpen, pickSave } from './file-dialog';
import type { Session } from './session';
import type { StatusBar } from './statusbar';
import { onAndroid, saveToDevice } from '../ui/android';
import { toast } from '../ui/toast';

function offerDevice(path: string): void {
  if (!onAndroid()) return;
  const name = path.split(/[\\/]/).pop() ?? path;
  const fill = (text: string, key: string, value: string): string => text.split(`{${key}}`).join(value);
  toast(fill(t("{name} is kept in FormRig's own storage on this device."), 'name', name), 'info', { actions: [{ label: t('Save to device...'), run: () => {
    void saveToDevice(path).then((label) => toast(label ? fill(t('Saved to {place}'), 'place', label) : fill(t('{name} was not saved to the device.'), 'name', name), label ? 'info' : 'error'));
  } }] });
}

export interface DocSummary {
  name: string;
  path: string | null;
  source_format: string | null;
  dirty: boolean;
  bounds: { min: number[]; max: number[] } | null;
  meshes: Array<{ name: string; vertices: number; triangles: number; skinned: boolean; morphs: number; influences: number }>;
  skeleton: { joints: Array<{ index: number; name: string; parent: number | null }> } | null;
  warnings: string[];
}

export interface FileCtx {
  commands: Commands;
  engine: EngineApi;
  status: StatusBar;
  session: Session;
  prefs: () => Prefs;
  toast: (text: string, kind?: 'info' | 'error') => void;
  onSummary: (s: DocSummary | null) => void;
}

export interface ProfileExport {
  profile: string;
  format: 'glb' | 'gltf' | 'vrm' | 'fbx' | 'usd';
  options?: Record<string, unknown>;
  route?: (route: string, path: string) => Promise<void>;
}

export interface GameExport {
  options?: Record<string, unknown>;
}

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

export async function writeOrAsk<T>(send: (overwrite: boolean) => Promise<T>, path: string, asked: boolean): Promise<T | null> {
  try { return await send(asked); } catch (err) {
    if (asked || !(err instanceof EngineError) || err.code !== 'exists') throw err;
  }
  if (!(await confirmAction('Replace file', `${t('This file already exists')}: ${path}`, t('Replace'), true))) return null;
  return send(true);
}

const FILE_EVENT = /^file[._]/;
const SWAPS = /^(file[._](new|open|import|save)|history[._](undo|redo))$/;
const NOTES_SHOWN = 3;
const NOTES_MS = 10000;

export class Files {
  private own: Promise<void> = Promise.resolve();
  private taken = '';
  private turn = 0;

  constructor(private readonly c: FileCtx) {}

  async refresh(): Promise<void> {
    try { this.c.onSummary(await this.c.engine.call<DocSummary>('doc.summary')); } catch { this.c.onSummary(null); }
  }

  changed(name: string): void {
    this.turn += 1;
    if (!FILE_EVENT.test(name)) this.c.session.touch();
    void (SWAPS.test(name) ? this.follow() : this.refresh());
  }

  private async follow(): Promise<void> {
    await this.own;
    const turn = this.turn;
    let s: DocSummary;
    try { s = await this.c.engine.call<DocSummary>('doc.summary'); } catch { this.c.onSummary(null); return; }
    if (turn !== this.turn) return this.follow();
    const open = this.c.session;
    const imported = s.path === open.path && JSON.stringify(s) === this.taken;
    if (open.active && !imported && (s.path !== open.path || s.dirty !== open.dirty || s.name !== open.docName)) {
      open.set(s.path, s.dirty, s.name);
      void open.pull();
    }
    this.c.onSummary(s);
  }

  private async guard<T>(label: string, run: () => Promise<T>): Promise<T | undefined> {
    const end = this.c.status.working(label);
    const work = run();
    this.own = Promise.all([this.own, work.then(() => undefined, () => undefined)]).then(() => undefined);
    try { return await work; } catch (err) {
      this.c.toast(message(err), 'error');
      this.c.status.setHint(message(err), true);
      return undefined;
    } finally { end(); }
  }

  private async mayReplace(): Promise<boolean> {
    const s = this.c.session;
    if (!s.active || !s.dirty || !this.c.prefs().askBeforeReplace) return true;
    const choice = await askSaveChanges(s.name());
    if (choice === 'cancel') return false;
    if (choice === 'save') return this.save();
    return true;
  }

  async newRig(): Promise<void> {
    if (!(await this.mayReplace())) return;
    await this.guard('New Rig', async () => {
      await this.c.engine.call('file.new', {});
      this.c.session.set(null, false, 'Untitled');
      await this.refresh();
    });
  }

  private landed(s: DocSummary, remember: string | null, kind: 'project' | 'model', project: string | null): void {
    this.taken = JSON.stringify(s);
    this.c.session.set(project, false, s.name || '');
    if (remember) this.c.session.remember(remember, kind, this.c.prefs().recentFileCount);
    this.c.onSummary(s);
    void this.c.session.pull();
    this.notes(s);
  }

  private notes(s: DocSummary): void {
    const notes = s.warnings ?? [];
    if (!notes.length) return;
    const more = notes.length > NOTES_SHOWN ? ` · +${notes.length - NOTES_SHOWN}` : '';
    toast(`${s.name}: ${notes.slice(0, NOTES_SHOWN).join(' · ')}${more}`, 'info', { ms: Math.max(NOTES_MS, this.c.prefs().noticeSeconds * 1000) });
  }

  async importPath(path: string): Promise<void> {
    if (!(await this.mayReplace())) return;
    await this.guard('Importing', async () => {
      const s = await this.c.engine.call<DocSummary>('file.import', { path });
      this.landed(s, path, 'model', null);
    });
  }

  async importMotion(path: string): Promise<void> {
    await this.guard('Importing clip', async () => {
      await this.c.engine.call('anim.import', { path });
      this.c.toast(t('Motion added to Retarget'));
    });
  }

  async importFile(file: File): Promise<void> {
    if (MOTION_EXT.test(file.name)) {
      await this.guard('Importing clip', async () => {
        await this.c.engine.upload(file, 'clip');
        this.c.toast(t('Motion added to Retarget'));
      });
      return;
    }
    if (!MODEL_EXT.test(file.name)) {
      this.c.toast(PROJECT_EXT.test(file.name) ? t('Open projects with File, Open Project.') : `${t('This file type is not supported')}: ${file.name}`, 'error');
      return;
    }
    if (!(await this.mayReplace())) return;
    await this.guard('Importing', async () => {
      const s = await this.c.engine.upload<DocSummary>(file);
      this.landed(s, s.path ?? null, 'model', null);
    });
  }

  async importCharacter(): Promise<void> {
    if (nativeDialogs()) {
      const path = await this.dialog(() => pickOpen('model'));
      if (path) await (MOTION_EXT.test(path) ? this.importMotion(path) : this.importPath(path));
      return;
    }
    const file = await pickBrowserFile('.glb,.gltf,.fbx,.obj,.vrm,.ply,.stl,.bvh');
    if (file) await this.importFile(file);
  }

  async importReceived(file: string): Promise<void> {
    if (!(await this.mayReplace())) return;
    await this.guard('Importing', async () => {
      const s = await takeReceived<DocSummary>(file);
      this.landed(s, s.path ?? null, 'model', null);
    });
  }

  async openPath(path: string): Promise<void> {
    if (/\.frgreturn$/i.test(path)) {
      await this.guard('Opening', async () => { await openReturn(path); });
      return;
    }
    if (MOTION_EXT.test(path)) { await this.importMotion(path); return; }
    if (MODEL_EXT.test(path)) { await this.importPath(path); return; }
    if (!(await this.mayReplace())) return;
    await this.guard('Opening', async () => {
      const s = await this.c.engine.call<DocSummary>('file.open', { path });
      this.landed(s, path, 'project', path);
    });
  }

  async openProject(): Promise<void> {
    const path = nativeDialogs() ? await this.dialog(() => pickOpen('project')) : await promptName('Open Project', '', 'Open');
    if (path) await this.openPath(path);
  }

  private async dialog<T>(run: () => Promise<T>): Promise<T | null> {
    try { return await run(); } catch (err) {
      this.c.toast(message(err), 'error');
      return null;
    }
  }

  private async target(kind: 'project' | 'glb' | 'gltf' | 'vrm' | 'bvh' | 'fbx' | 'usd', current: string | null, fallback: string): Promise<string | null> {
    if (nativeDialogs()) return this.dialog(() => pickSave(kind, current, fallback));
    const folder = await exportFolder();
    return promptName('Save As', current ?? `${folder}${fallback}`, 'Save');
  }

  async save(): Promise<boolean> {
    const s = this.c.session;
    if (!s.active) return false;
    if (s.path && PROJECT_EXT.test(s.path)) return this.saveTo(s.path, false);
    return this.saveAs();
  }

  async saveAs(): Promise<boolean> {
    const s = this.c.session;
    if (!s.active) return false;
    const base = (s.name() || 'Untitled').replace(/\.[^.]+$/, '');
    const path = await this.target('project', s.path, `${base}.frig`);
    if (!path) return false;
    const saved = await this.saveTo(path, nativeDialogs());
    if (saved) offerDevice(path);
    return saved;
  }

  private async saveTo(path: string, asked: boolean): Promise<boolean> {
    const saved = await this.guard('Saving', async () => {
      if (!(await writeOrAsk((overwrite) => this.c.engine.call('file.save', { path, overwrite }), path, asked))) return false;
      this.c.session.set(path, false, this.c.session.docName);
      this.c.session.remember(path, 'project', this.c.prefs().recentFileCount);
      void this.c.session.pull();
      await this.refresh();
      return true;
    });
    return saved === true;
  }

  async exportAs(format: 'glb' | 'gltf' | 'vrm' | 'bvh'): Promise<void> {
    const s = this.c.session;
    if (!s.active) return;
    const base = (s.name() || 'Untitled').replace(/\.[^.]+$/, '');
    const path = await this.target(format, null, `${base}.${format}`);
    if (!path) return;
    await this.guard('Exporting', async () => {
      if (!(await writeOrAsk((overwrite) => this.c.engine.call('file.export', { path, format, overwrite }), path, nativeDialogs()))) return;
      this.c.session.addOutput(path);
      this.c.toast(`${t('Exported')}: ${path}`);
      this.c.status.setHint(`${t('Exported')} · ${path}`);
      offerDevice(path);
    });
  }

  async exportProfile(req: ProfileExport): Promise<unknown> {
    const s = this.c.session;
    if (!s.active) return undefined;
    const base = (s.name() || 'Untitled').replace(/\.[^.]+$/, '');
    const path = await this.target(req.format, null, `${base}.${req.format}`);
    if (!path) return undefined;
    return this.guard('Exporting', async () => {
      const reply = await writeOrAsk((overwrite) => this.c.engine.call<{ route?: string; written?: boolean; message?: string }>('export.run', { profile: req.profile, path, options: req.options ?? {}, overwrite }), path, nativeDialogs());
      if (!reply) return undefined;
      if (reply.written === false) {
        this.c.toast(reply.message ?? t('Nothing was written'), 'error');
        return { ...reply, path };
      }
      if (typeof reply?.route === 'string' && reply.route && req.route) await req.route(reply.route, path);
      this.c.session.addOutput(path);
      this.c.toast(`${t('Exported')}: ${path}`);
      this.c.status.setHint(`${t('Exported')} · ${path}`);
      offerDevice(path);
      return { ...reply, path };
    });
  }

  async exportGame(req: GameExport): Promise<unknown> {
    const s = this.c.session;
    if (!s.active) return undefined;
    const base = (s.name() || 'Untitled').replace(/\.[^.]+$/, '');
    const path = await this.target('glb', null, `${base}-game.glb`);
    if (!path) return undefined;
    return this.guard('Exporting', async () => {
      const reply = await writeOrAsk((overwrite) => this.c.engine.call<Record<string, unknown>>('export.game.run', { ...(req.options ?? {}), path, overwrite }), path, nativeDialogs());
      if (!reply) return undefined;
      this.c.session.addOutput(path);
      this.c.toast(`${t('Exported')}: ${path}`);
      this.c.status.setHint(`${t('Exported')} · ${path}`);
      offerDevice(path);
      return { ...reply, path };
    });
  }

  async history(which: 'undo' | 'redo'): Promise<void> {
    if (!this.c.session.active) return;
    await this.guard(which === 'undo' ? 'Undo' : 'Redo', async () => {
      await this.c.engine.call(`history.${which}`, {});
      await this.refresh();
    });
  }
}

export function fileCommands(files: Files, session: Session): Command[] {
  const has = (): boolean => session.active;
  return [
    { id: 'file.new', label: 'New Rig', keys: ['Mod+N'], icon: 'newFile', run: () => files.newRig() },
    { id: 'file.import', label: 'Import Character...', keys: ['Mod+I'], icon: 'import', run: () => files.importCharacter() },
    { id: 'file.import_received', label: 'Import Received...', icon: 'import', run: (p) => (p && typeof p.file === 'string' ? files.importReceived(p.file) : undefined) },
    { id: 'file.open', label: 'Open Project...', keys: ['Mod+O'], icon: 'folderOpen', run: () => files.openProject() },
    { id: 'file.save', label: 'Save', keys: ['Mod+S'], icon: 'save', enabled: has, run: () => files.save() },
    { id: 'file.save_as', label: 'Save As...', keys: ['Mod+Shift+S'], enabled: has, run: () => files.saveAs() },
    { id: 'file.export_glb', label: 'Export GLB...', icon: 'export', enabled: has, run: () => files.exportAs('glb') },
    { id: 'file.export_gltf', label: 'Export glTF...', icon: 'export', enabled: has, run: () => files.exportAs('gltf') },
    { id: 'file.export_vrm', label: 'Export VRM...', icon: 'export', enabled: has, run: () => files.exportAs('vrm') },
    { id: 'file.export_bvh', label: 'Export BVH...', icon: 'export', enabled: has, run: () => files.exportAs('bvh') },
    { id: 'file.export_profile', label: 'Export for a Target...', icon: 'export', enabled: has, run: (p) => (p && typeof p.profile === 'string' ? files.exportProfile(p as unknown as ProfileExport) : undefined) },
    { id: 'file.export_game', label: 'Export for Games...', icon: 'export', enabled: has, run: (p) => files.exportGame((p ?? {}) as unknown as GameExport) },
    { id: 'history.undo', label: 'Undo', keys: ['Mod+Z'], icon: 'undo', enabled: has, run: () => files.history('undo') },
    { id: 'history.redo', label: 'Redo', keys: ['Mod+Shift+Z', 'Mod+Y'], icon: 'redo', enabled: has, run: () => files.history('redo') },
  ];
}
