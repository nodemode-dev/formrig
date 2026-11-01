export type ViewMode = 'shaded' | 'wire' | 'xray';
export type Tool = 'select' | 'orbit';

export interface JointInfo {
  index: number;
  name: string;
  parent: number | null;
  local: number[];
  world: number[];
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
}

export interface WorkspaceHandle {
  frame(): void;
  setView(mode: ViewMode): void;
  toggleSkeleton(): boolean;
  selectJoint(index: number | null): void;
  onSelect(cb: (index: number | null) => void): void;
}

export function jointPosition(j: JointInfo): [number, number, number] {
  return [j.world[12] ?? 0, j.world[13] ?? 0, j.world[14] ?? 0];
}
