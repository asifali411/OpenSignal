import type { LogicValue, NetId, PinId, Scope } from "./protocol";
import type { ChipViewDef, ChipViewInst, WireView } from "./view";

type GlobalProject = {
  id: string;
  name: string;
  version: string;
  createdAt: string;
  lastSavedAt: string;
  noOfComponents: number;
}

type ProjectCamera = {
  x: number;
  y: number;
  zoom: number;
};

type ProjectView = {
  root: {
    instances: ChipViewInst[];
    wires: WireView[];
  };
  defs: ChipViewDef[];
  camera?: ProjectCamera;
};

type ProjectPinValue = {
  id: PinId;
  value: LogicValue;
};

type ProjectNetValue = {
  id: NetId;
  value: LogicValue;
};

type ProjectScopeValues = {
  scope: Scope;
  pins: ProjectPinValue[];
  nets: ProjectNetValue[];
};

type LoadedProject = {
  view: ProjectView;
  values: ProjectScopeValues[];
  tick: number;
  ticksPerSecond: number;
  running: boolean;
  stable: boolean;
};

export {
  type GlobalProject,
  type ProjectCamera,
  type ProjectView,
  type ProjectPinValue,
  type ProjectNetValue,
  type ProjectScopeValues,
  type LoadedProject,
};
