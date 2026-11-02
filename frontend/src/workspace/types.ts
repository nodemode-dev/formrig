export type ViewMode = 'shaded' | 'wire' | 'xray';
export type Tool = 'select' | 'orbit';

export type RigMode = 'view' | 'markers' | 'skeleton' | 'paint' | 'pose' | 'face';
export type Vec3 = [number, number, number];

export interface JointInfo {
  index: number;
  name: string;
  parent: number | null;
  local: number[];
  world: number[];
  roll?: number;
  length?: number;
}

export interface RigMarker {
  id: string;
  label: string;
  side: string;
  mirror: string | null;
  required: boolean;
  position: Vec3 | null;
  source: string;
  skip?: boolean;
}

export interface RigTemplate {
  kind: string;
  fingers: number;
  spine: number;
  neck: number;
  tail: number;
  face: boolean;
  digitigrade?: boolean;
  legs?: number;
  segments?: number;
  ears?: boolean;
  jaw?: boolean;
}

export interface RigState {
  template: RigTemplate | null;
  stage: string;
  markers: RigMarker[];
  provisional_skin: boolean;
  skin_locks?: number[];
  confidence?: Record<string, number>;
}

export interface CheckIssue { code: string; message: string; fix: string | null }

export interface CheckComponent {
  index: number;
  mesh: string;
  vertices: number;
  triangles: number;
  closed: boolean;
  kind: string;
}

export interface CheckResult {
  components: CheckComponent[];
  open_edges: number;
  non_manifold_edges: number;
  degenerate: number;
  height_m: number;
  unit_hint: string;
  facing: string;
  up: string;
  symmetry: { axis: string; error: number };
  pose: string;
  arm_angle_deg: number | null;
  issues: CheckIssue[];
}

export interface MeshInfo {
  name: string;
  vertices: number;
  triangles: number;
  skinned: boolean;
  morphs: number;
  influences: number;
}

export interface DocSummary {
  name: string;
  path: string | null;
  source_format: string | null;
  dirty: boolean;
  units: string;
  up: string;
  bounds: { min: number[]; max: number[] } | null;
  meshes: MeshInfo[];
  skeleton: { joints: JointInfo[] } | null;
  warnings: string[];
  skin_locks?: number[];
  rig?: RigState;
}

export interface WorkspaceHandle {
  setRigMode(mode: RigMode): void;
  rigMode(): RigMode;
  canPaint(): boolean;
  applyTemplate(kind: string, face: boolean, extra?: Partial<RigTemplate>): Promise<boolean>;
  frame(): void;
  setView(mode: ViewMode): void;
  toggleSkeleton(): boolean;
  selectJoint(index: number | null): void;
  onSelect(cb: (index: number | null) => void): void;
}

export function jointPosition(j: JointInfo): [number, number, number] {
  return [j.world[12] ?? 0, j.world[13] ?? 0, j.world[14] ?? 0];
}
