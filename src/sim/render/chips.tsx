import {
  createContext,
  ReactNode,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type {
  ChipDefId,
  ChipInstId,
  ChipKind,
  EventBatch,
  LogicValue,
  NetId,
  PinDir,
  PinId,
  RejectReason,
  Scope,
  SubscriptionSnapshot,
  WireId,
} from "@/types/protocol";
import type {
  ChipViewDef,
  ChipViewInst,
  ViewBounds,
  ViewColor,
  ViewPin,
  WireView,
} from "@/types/view";
import { useToast } from "@/site/providers/ToastProvider";
import { useConfig } from "@/site/providers/ConfigProvider";
import type { LoadedProject, ProjectView } from "@/types/project";
import colorFromString from "@/util/color/string-to-color";
import { open as openFileDialog, save as saveFileDialog } from "@tauri-apps/plugin-dialog";
import {
  exportChip as exportChipFile,
  getSubscriptions,
  importChip as importChipFile,
  loadProject as loadProjectFile,
  onSimEvents,
  saveProject as saveProjectFile,
  setVisibleScopes,
  submitCommands,
} from "../bridge";
import {
  buildChipDefLookup,
  chipLayout,
  findPinById,
  type ChipDefLookup,
} from "./chip-layout";
import { useWorld } from "./world";

interface ChipsContextValue {
  chips: ChipViewInst[];
  wires: WireView[];
  defs: ChipViewDef[];
  pinValues: Record<PinId, LogicValue>;
  netValues: Record<NetId, LogicValue>;
  subscriptions: SubscriptionSnapshot | null;
  pendingPinId: PinId | null;
  activeScope: Scope;
  openDef: ChipViewDef | null;
  simState: SimState;
  canUndo: boolean;
  canRedo: boolean;
  placeChip: (kind: ChipKind) => Promise<void>;
  removeChip: (chipId: ChipInstId) => Promise<void>;
  moveChip: (chipId: ChipInstId, x: number, y: number) => void;
  openChip: (defId: ChipDefId) => Promise<void>;
  closeChip: () => Promise<void>;
  connectPin: (pinId: PinId) => Promise<void>;
  disconnectWire: (wireId: WireId) => Promise<void>;
  setInput: (pinId: PinId, value: LogicValue) => Promise<void>;
  toggleInput: (chipId: ChipInstId) => Promise<void>;
  setSimSpeed: (ticksPerSecond: number) => Promise<void>;
  stepSim: (ticks: number) => Promise<void>;
  undo: () => Promise<void>;
  redo: () => Promise<void>;
  newChip: () => Promise<void>;
  saveChip: (name: string) => Promise<ChipDefId | null>;
  saveProject: () => Promise<void>;
  exportChip: (defId: ChipDefId) => Promise<void>;
  importChip: () => Promise<void>;
}

const ChipsContext = createContext<ChipsContextValue | null>(null);

const GRID_SIZE = 25;
const PLACEMENT_STAGGER = 10;
const ROOT_SCOPE: Scope = { type: "root" };
const EMPTY_VALUES: Record<string, LogicValue> = {};
const AUTOSAVE_DELAY_MS = 1500;

const colorFromKey = (key: string): ViewColor => {
  const [red, green, blue] = colorFromString(key);

  return { red, green, blue, alpha: 1 };
};

const chipColor = (kind: ChipKind, defs: ChipDefLookup): ViewColor => {
  if (typeof kind !== "string") {
    const def = defs.get(kind.custom);

    return def ? { ...def.color } : colorFromKey(kind.custom);
  }

  if (kind == "in1" || kind == "out1") {
    return {
      red: 216,
      green: 117,
      blue: 125,
      alpha: 1,
    }
  }

  return colorFromKey(kind);
};

type ScopeValues = Record<string, Record<string, LogicValue>>;

type LayoutChange = {
  scope: Scope;
  addedChips?: ChipViewInst[];
  removedChips?: ChipViewInst[];
  addedWires?: WireView[];
  removedWires?: WireView[];
};

type LayoutTransaction = {
  txId: number;
  changes: LayoutChange[];
};

const mergeById = <T extends { id: string }>(base: T[], additions: T[]): T[] => {
  if (additions.length === 0) {
    return base;
  }

  const merged = new Map(base.map((item) => [item.id, item]));

  for (const item of additions) {
    merged.set(item.id, item);
  }

  return [...merged.values()];
};

type SimState = {
  running: boolean;
  tick: number;
  ticksPerSecond: number;
  stable: boolean;
};

const scopeKey = (scope: Scope) =>
  scope.type === "root" ? "root" : `chip:${scope.defId}`;

const mergeScopeValues = (
  previous: ScopeValues,
  next: ScopeValues,
): ScopeValues => {
  const merged = { ...previous };

  for (const [scope, values] of Object.entries(next)) {
    merged[scope] = { ...(merged[scope] ?? {}), ...values };
  }

  return merged;
};

const snapToGrid = (value: number) =>
  Math.round(value / GRID_SIZE) * GRID_SIZE;

const computeBounds = (
  chips: ChipViewInst[],
  defs?: ChipDefLookup,
): ViewBounds => {
  if (chips.length === 0) {
    return { x: 0, y: 0, width: 0, height: 0 };
  }

  let minX = Number.POSITIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;

  for (const chip of chips) {
    const layout = chipLayout(chip.kind, defs);
    minX = Math.min(minX, chip.x - layout.width / 2);
    minY = Math.min(minY, chip.y - layout.height / 2);
    maxX = Math.max(maxX, chip.x + layout.width / 2);
    maxY = Math.max(maxY, chip.y + layout.height / 2);
  }

  return { x: minX, y: minY, width: maxX - minX, height: maxY - minY };
};

const collectViewDefs = (
  defs: ChipViewDef[],
  rootId: ChipDefId,
): ChipViewDef[] => {
  const byId = new Map(defs.map((def) => [def.id, def]));
  const visited = new Set<ChipDefId>();
  const ordered: ChipViewDef[] = [];

  const visit = (id: ChipDefId): boolean => {
    if (visited.has(id)) {
      return true;
    }

    const def = byId.get(id);

    if (!def) {
      return false;
    }

    visited.add(id);

    for (const instance of def.layout.instances) {
      if (typeof instance.kind !== "string" && !visit(instance.kind.custom)) {
        return false;
      }
    }

    ordered.push({
      ...def,
      layout: {
        ...def.layout,
        wires: def.layout.wires.filter((wire) => !wire.pending),
      },
    });

    return true;
  };

  return visit(rootId) ? ordered : [];
};

const buildPins = (kind: ChipKind, defs?: ChipDefLookup): ViewPin[] => {
  if (typeof kind !== "string") {
    const def = defs?.get(kind.custom);

    if (!def) {
      return [];
    }

    return def.pins.map((pin) => ({
      id: crypto.randomUUID(),
      dir: pin.dir,
    }));
  }

  const layout = chipLayout(kind);
  const inputs: ViewPin[] = Array.from({ length: layout.inputs }, () => ({
    id: crypto.randomUUID(),
    dir: "In" as PinDir,
  }));
  const outputs: ViewPin[] = Array.from({ length: layout.outputs }, () => ({
    id: crypto.randomUUID(),
    dir: "Out" as PinDir,
  }));

  return [...inputs, ...outputs];
};

const describeRejection = (reason: RejectReason): string => {
  switch (reason.type) {
    case "duplicate_chip":
      return "A chip with this ID already exists";
    case "duplicate_wire":
      return "A wire with this ID already exists";
    case "definition_cycle":
      return "A chip cannot contain itself, directly or indirectly";
    case "unknown_def":
      return "That chip definition no longer exists";
    case "unknown_pin":
      return "That pin no longer exists";
    case "unknown_wire":
      return "That wire no longer exists";
    case "not_supported":
      return reason.detail;
    case "validation": {
      const [error] = reason.errors;

      if (!error) {
        return "That connection is not valid";
      }

      if ("width_mismatch" in error) {
        return `Bus width mismatch: expected ${error.width_mismatch.expected} bit(s), found ${error.width_mismatch.found}`;
      }

      if ("value_width_mismatch" in error) {
        return `Value width mismatch: expected ${error.value_width_mismatch.expected} bit(s), found ${error.value_width_mismatch.found}`;
      }

      if ("multiple_drivers" in error) {
        return "Only one output can drive a net";
      }

      if ("direction_mismatch" in error) {
        return "Connect an output pin to an input pin";
      }

      if ("cycle" in error) {
        return "That connection would create a loop";
      }

      if ("unknown_pin" in error) {
        return "That pin no longer exists";
      }

      return "That connection is not valid";
    }
    default:
      return `Could not update the circuit (${reason.type
        .split("_")
        .join(" ")})`;
  }
};

const isBitHigh = (value: LogicValue | undefined) =>
  typeof value === "object" && value !== null && "Bit" in value && value.Bit;

const ChipsProvider = ({ children }: { children: ReactNode }) => {
  const [rootChips, setRootChips] = useState<ChipViewInst[]>([]);
  const [rootWires, setRootWires] = useState<WireView[]>([]);
  const [defs, setDefs] = useState<ChipViewDef[]>([]);
  const [openDefId, setOpenDefId] = useState<ChipDefId | null>(null);
  const [scopedPinValues, setScopedPinValues] = useState<ScopeValues>({});
  const [scopedNetValues, setScopedNetValues] = useState<ScopeValues>({});
  const [subscriptions, setSubscriptions] =
    useState<SubscriptionSnapshot | null>(null);
  const [pendingPinId, setPendingPinId] = useState<PinId | null>(null);
  const [simState, setSimState] = useState<SimState>({
    running: false,
    tick: 0,
    ticksPerSecond: 1,
    stable: true,
  });
  const [history, setHistory] = useState({ canUndo: false, canRedo: false });
  const layoutJournal = useRef<Map<number, LayoutTransaction>>(new Map());
  const { world, changeWorld } = useWorld();
  const { config } = useConfig();
  const { addToast } = useToast();
  const loadedProjectId = useRef<string | null>(null);
  const autosaveProjectId = useRef<string | null>(null);
  const warnedDefId = useRef<ChipDefId | null>(null);
  const lastStableRef = useRef(true);
  const defLookup = useMemo(() => buildChipDefLookup(defs), [defs]);
  const openDef = useMemo(
    () => (openDefId ? defs.find((def) => def.id === openDefId) ?? null : null),
    [defs, openDefId],
  );
  const openDefIdValue = openDef?.id ?? null;
  const activeScope = useMemo<Scope>(
    () =>
      openDefIdValue
        ? { type: "chip", defId: openDefIdValue }
        : ROOT_SCOPE,
    [openDefIdValue],
  );
  const activeScopeKey = scopeKey(activeScope);
  const chips = openDef ? openDef.layout.instances : rootChips;
  const wires = openDef ? openDef.layout.wires : rootWires;
  const pinValues = scopedPinValues[activeScopeKey] ?? EMPTY_VALUES;
  const netValues = scopedNetValues[activeScopeKey] ?? EMPTY_VALUES;
  const activeScopeRef = useRef(activeScope);
  activeScopeRef.current = activeScope;

  const setActiveChips = useCallback(
    (updater: (previous: ChipViewInst[]) => ChipViewInst[]) => {
      if (openDefIdValue) {
        setDefs((previous) =>
          previous.map((def) =>
            def.id === openDefIdValue
              ? {
                  ...def,
                  layout: {
                    ...def.layout,
                    instances: updater(def.layout.instances),
                  },
                }
              : def,
          ),
        );
        return;
      }

      setRootChips(updater);
    },
    [openDefIdValue],
  );

  const setActiveWires = useCallback(
    (updater: (previous: WireView[]) => WireView[]) => {
      if (openDefIdValue) {
        setDefs((previous) =>
          previous.map((def) =>
            def.id === openDefIdValue
              ? {
                  ...def,
                  layout: {
                    ...def.layout,
                    wires: updater(def.layout.wires),
                  },
                }
              : def,
          ),
        );
        return;
      }

      setRootWires(updater);
    },
    [openDefIdValue],
  );

  const updateScopeChips = useCallback(
    (scope: Scope, updater: (previous: ChipViewInst[]) => ChipViewInst[]) => {
      if (scope.type === "root") {
        setRootChips(updater);
        return;
      }

      setDefs((previous) =>
        previous.map((def) =>
          def.id === scope.defId
            ? {
                ...def,
                layout: {
                  ...def.layout,
                  instances: updater(def.layout.instances),
                },
              }
            : def,
        ),
      );
    },
    [],
  );

  const updateScopeWires = useCallback(
    (scope: Scope, updater: (previous: WireView[]) => WireView[]) => {
      if (scope.type === "root") {
        setRootWires(updater);
        return;
      }

      setDefs((previous) =>
        previous.map((def) =>
          def.id === scope.defId
            ? {
                ...def,
                layout: {
                  ...def.layout,
                  wires: updater(def.layout.wires),
                },
              }
            : def,
        ),
      );
    },
    [],
  );

  const recordLayoutTx = useCallback(
    (txId: number, changes: LayoutChange[]) => {
      if (changes.length === 0) {
        return;
      }

      const existing = layoutJournal.current.get(txId);

      if (existing) {
        existing.changes.push(...changes);
        return;
      }

      layoutJournal.current.set(txId, { txId, changes: [...changes] });
    },
    [],
  );

  const applyLayoutTransaction = useCallback(
    (txId: number, direction: "undo" | "redo") => {
      const transaction = layoutJournal.current.get(txId);

      if (!transaction) {
        return;
      }

      const undo = direction === "undo";

      for (const change of transaction.changes) {
        const removableChipIds = new Set(
          (undo ? change.addedChips : change.removedChips)?.map(
            (chip) => chip.id,
          ) ?? [],
        );
        const readdedChips =
          (undo ? change.removedChips : change.addedChips) ?? [];

        updateScopeChips(change.scope, (previous) =>
          mergeById(
            previous.filter((chip) => !removableChipIds.has(chip.id)),
            readdedChips,
          ),
        );

        const removableWireIds = new Set(
          (undo ? change.addedWires : change.removedWires)?.map(
            (wire) => wire.id,
          ) ?? [],
        );
        const readdedWires =
          (undo ? change.removedWires : change.addedWires) ?? [];

        updateScopeWires(change.scope, (previous) =>
          mergeById(
            previous.filter((wire) => !removableWireIds.has(wire.id)),
            readdedWires,
          ),
        );
      }
    },
    [updateScopeChips, updateScopeWires],
  );

  useEffect(() => {
    let disposed = false;

    const syncSubscriptions = async () => {
      try {
        const snapshot = await getSubscriptions();

        if (disposed) {
          return;
        }

        const hasRoot = snapshot.visible.some(
          (scope) => scope.type === "root",
        );
        const visible = hasRoot
          ? snapshot.visible
          : [ROOT_SCOPE, ...snapshot.visible];

        await setVisibleScopes(visible);

        if (disposed) {
          return;
        }

        setSubscriptions(await getSubscriptions());
      } catch (error) {
        console.error("Failed to subscribe to the top-level scope:", error);

        if (!disposed) {
          addToast("Failed to subscribe to the circuit", {
            variant: "error",
          });
        }
      }
    };

    void syncSubscriptions();

    return () => {
      disposed = true;
    };
  }, [addToast]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;

    onSimEvents((batch) => {
      if (disposed) {
        return;
      }

      const pins: ScopeValues = {};
      const nets: ScopeValues = {};

      const recordValue = (
        target: ScopeValues,
        scope: Scope,
        id: string,
        value: LogicValue,
      ) => {
        const key = scopeKey(scope);
        target[key] = { ...(target[key] ?? {}), [id]: value };
      };

      const updateWires = (
        scope: Scope,
        updater: (previous: WireView[]) => WireView[],
      ) => {
        if (scope.type === "root") {
          setRootWires(updater);
          return;
        }

        setDefs((previous) =>
          previous.map((def) =>
            def.id === scope.defId
              ? {
                  ...def,
                  layout: {
                    ...def.layout,
                    wires: updater(def.layout.wires),
                  },
                }
              : def,
          ),
        );
      };

      const updateChips = (
        scope: Scope,
        updater: (previous: ChipViewInst[]) => ChipViewInst[],
      ) => {
        if (scope.type === "root") {
          setRootChips(updater);
          return;
        }

        setDefs((previous) =>
          previous.map((def) =>
            def.id === scope.defId
              ? {
                  ...def,
                  layout: {
                    ...def.layout,
                    instances: updater(def.layout.instances),
                  },
                }
              : def,
          ),
        );
      };

      for (const event of batch.events) {
        if (event.type === "set_pin") {
          recordValue(pins, event.scope, event.pinId, event.value);
        } else if (event.type === "set_net") {
          recordValue(nets, event.scope, event.netId, event.value);
        } else if (event.type === "chip_removed") {
          updateChips(event.scope, (previous) =>
            previous.filter((chip) => chip.id !== event.chipId),
          );
        } else if (event.type === "wire_added") {
          updateWires(event.scope, (previous) => {
            const existing = previous.find(
              (wire) => wire.id === event.wireId,
            );

            if (existing) {
              if (!existing.pending) {
                return previous;
              }

              return previous.map((wire) =>
                wire.id === event.wireId ? { ...wire, pending: false } : wire,
              );
            }

            return [
              ...previous,
              {
                id: event.wireId,
                fromPin: event.fromPin,
                toPin: event.toPin,
              },
            ];
          });
        } else if (event.type === "wire_removed") {
          updateWires(event.scope, (previous) =>
            previous.filter((wire) => wire.id !== event.wireId),
          );
        } else if (event.type === "wire_rejected") {
          updateWires(activeScopeRef.current, (previous) =>
            previous.filter((wire) => wire.id !== event.wireId),
          );
        } else if (event.type === "def_updated") {
          setDefs((previous) =>
            previous.map((def) =>
              def.id === event.defId
                ? { ...def, name: event.name, version: event.version }
                : def,
            ),
          );

          const active = activeScopeRef.current;

          if (
            event.usageCount > 0 &&
            active.type === "chip" &&
            active.defId === event.defId &&
            warnedDefId.current !== event.defId
          ) {
            warnedDefId.current = event.defId;
            addToast(
              `This chip is used by ${event.usageCount} ${
                event.usageCount === 1 ? "instance" : "instances"
              }; changes apply to all of them`,
              { variant: "warning" },
            );
          }
        } else if (event.type === "sim_state") {
          if (!event.stable && lastStableRef.current) {
            addToast("Circuit is unstable; simulation paused", {
              variant: "warning",
            });
          }
          lastStableRef.current = event.stable;
          setSimState({
            running: event.running,
            tick: event.tick,
            ticksPerSecond: event.ticksPerSecond,
            stable: event.stable,
          });
        } else if (event.type === "tick") {
          setSimState((previous) => ({ ...previous, tick: event.tick }));
        } else if (event.type === "history") {
          setHistory({ canUndo: event.canUndo, canRedo: event.canRedo });
        }
      }

      if (Object.keys(pins).length > 0) {
        setScopedPinValues((previous) => mergeScopeValues(previous, pins));
      }

      if (Object.keys(nets).length > 0) {
        setScopedNetValues((previous) => mergeScopeValues(previous, nets));
      }
    })
      .then((stop) => {
        if (disposed) {
          stop();
          return;
        }

        unlisten = stop;
      })
      .catch((error) => {
        console.error("Failed to subscribe to simulation events:", error);
        addToast("Failed to subscribe to simulation events", {
          variant: "error",
        });
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [addToast]);

  const applyLoadedProject = useCallback(
    (loaded: LoadedProject | null) => {
      const view = loaded?.view;

      setRootChips(view?.root?.instances ?? []);
      setRootWires(
        view?.root?.wires?.filter((wire) => !wire.pending) ?? [],
      );
      setDefs(
        (view?.defs ?? []).map((def) => ({
          ...def,
          version: def.version ?? 1,
        })),
      );
      setOpenDefId(null);
      setPendingPinId(null);
      warnedDefId.current = null;
      layoutJournal.current.clear();
      setHistory({ canUndo: false, canRedo: false });

      const pins: ScopeValues = {};
      const nets: ScopeValues = {};

      for (const values of loaded?.values ?? []) {
        const key = scopeKey(values.scope);
        pins[key] = Object.fromEntries(
          values.pins.map((pin) => [pin.id, pin.value]),
        );
        nets[key] = Object.fromEntries(
          values.nets.map((net) => [net.id, net.value]),
        );
      }

      setScopedPinValues(pins);
      setScopedNetValues(nets);
      const stable = loaded?.stable ?? true;
      lastStableRef.current = stable;
      setSimState({
        running: loaded?.running ?? false,
        tick: loaded?.tick ?? 0,
        ticksPerSecond: loaded?.ticksPerSecond ?? 1,
        stable,
      });

      if (view?.camera) {
        changeWorld({
          camera: {
            ...world.camera,
            x: view.camera.x,
            y: view.camera.y,
            zoom: view.camera.zoom,
          },
        });
      }
    },
    [changeWorld, world.camera],
  );

  useEffect(() => {
    const projectId = config?.id;

    if (!projectId || loadedProjectId.current === projectId) {
      return;
    }

    loadedProjectId.current = projectId;
    autosaveProjectId.current = null;

    const load = async () => {
      try {
        const loaded = await loadProjectFile(projectId);

        if (loadedProjectId.current !== projectId) {
          return;
        }

        applyLoadedProject(loaded);
        await setVisibleScopes([ROOT_SCOPE]);
        setSubscriptions(await getSubscriptions());
        autosaveProjectId.current = projectId;
      } catch (error) {
        console.error("Failed to load project:", error);
        addToast("Failed to load project", { variant: "error" });
      }
    };

    void load();
  }, [addToast, applyLoadedProject, config?.id]);

  useEffect(() => {
    if (!simState.running || simState.ticksPerSecond <= 0) {
      return;
    }

    let disposed = false;
    let timer: number | undefined;
    const interval = Math.max(1000 / simState.ticksPerSecond, 8);

    const run = async () => {
      if (disposed) {
        return;
      }

      try {
        await submitCommands([{ type: "step", ticks: 1 }]);
      } catch (error) {
        console.error("Failed to step the simulation:", error);
      }

      if (!disposed) {
        timer = window.setTimeout(run, interval);
      }
    };

    timer = window.setTimeout(run, interval);

    return () => {
      disposed = true;

      if (timer !== undefined) {
        window.clearTimeout(timer);
      }
    };
  }, [simState.running, simState.ticksPerSecond]);

  const placeChip = useCallback(
    async (kind: ChipKind) => {
      const pins = buildPins(kind, defLookup);

      if (pins.length === 0) {
        addToast("That chip definition no longer exists", {
          variant: "error",
        });
        return;
      }

      const chipId = crypto.randomUUID();
      const stagger = (chips.length % 5) * PLACEMENT_STAGGER;
      const x = snapToGrid(world.camera.x + stagger);
      const y = snapToGrid(world.camera.y + stagger);
      const color = chipColor(kind, defLookup);

      try {
        const batch = await submitCommands([
          {
            type: "add_chip",
            scope: activeScope,
            chipId,
            kind,
            pins: pins.map((pin) => ({ id: pin.id, dir: pin.dir })),
          },
        ]);

        const rejected = batch.events.find(
          (event) => event.type === "rejected",
        );

        if (rejected && rejected.type === "rejected") {
          addToast(describeRejection(rejected.reason), { variant: "error" });
          return;
        }

        const added = batch.events.find(
          (event) => event.type === "chip_added" && event.chipId === chipId,
        );

        if (!added || added.type !== "chip_added") {
          addToast("Chip placement was not confirmed", { variant: "error" });
          return;
        }

        const placedChip: ChipViewInst = {
          id: chipId,
          kind,
          x,
          y,
          color,
          pins,
        };

        setActiveChips((previous) => [...previous, placedChip]);
        recordLayoutTx(batch.batchId, [
          { scope: activeScope, addedChips: [placedChip] },
        ]);
      } catch (error) {
        console.error("Failed to place chip:", error);
        addToast("Failed to place chip", { variant: "error" });
      }
    },
    [
      activeScope,
      addToast,
      chips.length,
      defLookup,
      recordLayoutTx,
      setActiveChips,
      world,
    ],
  );

  const moveChip = useCallback(
    (chipId: ChipInstId, x: number, y: number) => {
      const snappedX = snapToGrid(x);
      const snappedY = snapToGrid(y);

      setActiveChips((previous) => {
        let changed = false;
        const next = previous.map((chip) => {
          if (
            chip.id !== chipId ||
            (chip.x === snappedX && chip.y === snappedY)
          ) {
            return chip;
          }

          changed = true;
          return { ...chip, x: snappedX, y: snappedY };
        });

        return changed ? next : previous;
      });
    },
    [setActiveChips],
  );

  const removeChip = useCallback(
    async (chipId: ChipInstId) => {
      const chip = chips.find((candidate) => candidate.id === chipId);
      const pinIds = new Set(chip?.pins.map((pin) => pin.id) ?? []);
      const removedWires = wires.filter(
        (wire) => pinIds.has(wire.fromPin) || pinIds.has(wire.toPin),
      );

      try {
        const batch = await submitCommands([
          { type: "remove_chip", scope: activeScope, chipId },
        ]);

        const rejected = batch.events.find(
          (event) => event.type === "rejected",
        );

        if (rejected && rejected.type === "rejected") {
          addToast(describeRejection(rejected.reason), { variant: "error" });
          return;
        }

        const removed = batch.events.find(
          (event) => event.type === "chip_removed" && event.chipId === chipId,
        );

        if (!removed || removed.type !== "chip_removed") {
          addToast("Chip removal was not confirmed", { variant: "error" });
          return;
        }

        setActiveChips((previous) =>
          previous.filter((candidate) => candidate.id !== chipId),
        );
        setActiveWires((previous) =>
          previous.filter(
            (wire) => !pinIds.has(wire.fromPin) && !pinIds.has(wire.toPin),
          ),
        );
        setPendingPinId((previous) =>
          previous && pinIds.has(previous) ? null : previous,
        );
        recordLayoutTx(batch.batchId, [
          {
            scope: activeScope,
            removedChips: chip ? [chip] : [],
            removedWires,
          },
        ]);
      } catch (error) {
        console.error("Failed to remove chip:", error);
        addToast("Failed to remove chip", { variant: "error" });
      }
    },
    [
      activeScope,
      addToast,
      chips,
      recordLayoutTx,
      setActiveChips,
      setActiveWires,
      wires,
    ],
  );

  const connectPin = useCallback(
    async (pinId: PinId) => {
      if (!pendingPinId) {
        setPendingPinId(pinId);
        return;
      }

      if (pendingPinId === pinId) {
        setPendingPinId(null);
        return;
      }

      const pending = findPinById(chips, pendingPinId);
      const target = findPinById(chips, pinId);

      if (!pending || !target) {
        setPendingPinId(null);
        return;
      }

      const pendingIsOutput =
        pending.pin.dir === "Out" || pending.pin.dir === "InOut";
      const targetIsOutput =
        target.pin.dir === "Out" || target.pin.dir === "InOut";

      if (pendingIsOutput === targetIsOutput) {
        addToast("Connect an output pin to an input pin", {
          variant: "error",
        });
        setPendingPinId(null);
        return;
      }

      const fromPin = pendingIsOutput ? pending.pin : target.pin;
      const toPin = pendingIsOutput ? target.pin : pending.pin;
      const wireId = crypto.randomUUID();
      const wire: WireView = {
        id: wireId,
        fromPin: fromPin.id,
        toPin: toPin.id,
      };

      setPendingPinId(null);
      setActiveWires((previous) => [
        ...previous,
        { ...wire, pending: true },
      ]);

      const removeOptimisticWire = () =>
        setActiveWires((previous) =>
          previous.filter((wire) => wire.id !== wireId),
        );

      try {
        const batch = await submitCommands([
          {
            type: "connect",
            scope: activeScope,
            wireId,
            fromPin: fromPin.id,
            toPin: toPin.id,
          },
        ]);

        const rejected = batch.events.find(
          (event) => event.type === "rejected",
        );

        if (rejected && rejected.type === "rejected") {
          removeOptimisticWire();
          addToast(describeRejection(rejected.reason), { variant: "error" });
          return;
        }

        const wireRejected = batch.events.find(
          (event) => event.type === "wire_rejected" && event.wireId === wireId,
        );

        if (wireRejected && wireRejected.type === "wire_rejected") {
          removeOptimisticWire();
          addToast(describeRejection(wireRejected.reason), {
            variant: "error",
          });
          return;
        }

        const added = batch.events.find(
          (event) => event.type === "wire_added" && event.wireId === wireId,
        );

        if (!added || added.type !== "wire_added") {
          removeOptimisticWire();
          addToast("Wire connection was not confirmed", { variant: "error" });
          return;
        }

        setActiveWires((previous) =>
          previous.map((existing) =>
            existing.id === wireId ? { ...existing, pending: false } : existing,
          ),
        );
        recordLayoutTx(batch.batchId, [
          { scope: activeScope, addedWires: [wire] },
        ]);
      } catch (error) {
        removeOptimisticWire();
        console.error("Failed to connect pins:", error);
        addToast("Failed to connect pins", { variant: "error" });
      }
    },
    [
      activeScope,
      addToast,
      chips,
      pendingPinId,
      recordLayoutTx,
      setActiveWires,
    ],
  );

  const disconnectWire = useCallback(
    async (wireId: WireId) => {
      const wire = wires.find((candidate) => candidate.id === wireId);

      try {
        const batch = await submitCommands([
          { type: "disconnect", scope: activeScope, wireId },
        ]);

        const rejected = batch.events.find(
          (event) => event.type === "rejected",
        );

        if (rejected && rejected.type === "rejected") {
          addToast(describeRejection(rejected.reason), { variant: "error" });
          return;
        }

        const removed = batch.events.find(
          (event) => event.type === "wire_removed" && event.wireId === wireId,
        );

        if (!removed || removed.type !== "wire_removed") {
          addToast("Wire removal was not confirmed", { variant: "error" });
          return;
        }

        setActiveWires((previous) =>
          previous.filter((candidate) => candidate.id !== wireId),
        );
        setPendingPinId(null);
        recordLayoutTx(batch.batchId, [
          { scope: activeScope, removedWires: wire ? [wire] : [] },
        ]);
      } catch (error) {
        console.error("Failed to remove wire:", error);
        addToast("Failed to remove wire", { variant: "error" });
      }
    },
    [activeScope, addToast, recordLayoutTx, setActiveWires, wires],
  );

  const setInput = useCallback(
    async (pinId: PinId, value: LogicValue) => {
      try {
        const batch = await submitCommands([
          { type: "set_input", scope: activeScope, pinId, value },
        ]);

        const rejected = batch.events.find(
          (event) => event.type === "rejected",
        );

        if (rejected && rejected.type === "rejected") {
          addToast(describeRejection(rejected.reason), { variant: "error" });
          return;
        }

        const confirmed = batch.events.find(
          (event) => event.type === "set_pin" && event.pinId === pinId,
        );

        if (!confirmed || confirmed.type !== "set_pin") {
          addToast("Input change was not confirmed", { variant: "error" });
          return;
        }

        setScopedPinValues((previous) =>
          mergeScopeValues(previous, {
            [activeScopeKey]: { [pinId]: confirmed.value },
          }),
        );
      } catch (error) {
        console.error("Failed to set input:", error);
        addToast("Failed to set input", { variant: "error" });
      }
    },
    [activeScope, activeScopeKey, addToast],
  );

  const toggleInput = useCallback(
    async (chipId: ChipInstId) => {
      const chip = chips.find((candidate) => candidate.id === chipId);
      const pin = chip?.pins.find(
        (candidate) => candidate.dir === "Out" || candidate.dir === "InOut",
      );

      if (!pin) {
        return;
      }

      await setInput(pin.id, { Bit: !isBitHigh(pinValues[pin.id]) });
    },
    [chips, pinValues, setInput],
  );

  const setSimSpeed = useCallback(
    async (ticksPerSecond: number) => {
      try {
        const batch = await submitCommands([
          { type: "set_sim_speed", ticksPerSecond },
        ]);

        const rejected = batch.events.find(
          (event) => event.type === "rejected",
        );

        if (rejected && rejected.type === "rejected") {
          addToast(describeRejection(rejected.reason), { variant: "error" });
        }
      } catch (error) {
        console.error("Failed to change simulation speed:", error);
        addToast("Failed to change simulation speed", { variant: "error" });
      }
    },
    [addToast],
  );

  const stepSim = useCallback(
    async (ticks: number) => {
      try {
        await submitCommands([{ type: "step", ticks }]);
      } catch (error) {
        console.error("Failed to step the simulation:", error);
        addToast("Failed to step the simulation", { variant: "error" });
      }
    },
    [addToast],
  );

  const applyHistoryEvent = useCallback((batch: EventBatch) => {
    const historyEvent = batch.events.find(
      (event) => event.type === "history",
    );

    if (historyEvent && historyEvent.type === "history") {
      setHistory({
        canUndo: historyEvent.canUndo,
        canRedo: historyEvent.canRedo,
      });
    }
  }, []);

  const undo = useCallback(async () => {
    try {
      const batch = await submitCommands([{ type: "undo" }]);
      const rejected = batch.events.find(
        (event) => event.type === "rejected",
      );

      if (rejected && rejected.type === "rejected") {
        addToast(describeRejection(rejected.reason), { variant: "error" });
        return;
      }

      const undone = batch.events.find((event) => event.type === "undone");

      if (undone && undone.type === "undone") {
        applyLayoutTransaction(undone.txId, "undo");
      }

      applyHistoryEvent(batch);
    } catch (error) {
      console.error("Failed to undo:", error);
      addToast("Failed to undo", { variant: "error" });
    }
  }, [addToast, applyHistoryEvent, applyLayoutTransaction]);

  const redo = useCallback(async () => {
    try {
      const batch = await submitCommands([{ type: "redo" }]);
      const rejected = batch.events.find(
        (event) => event.type === "rejected",
      );

      if (rejected && rejected.type === "rejected") {
        addToast(describeRejection(rejected.reason), { variant: "error" });
        return;
      }

      const redone = batch.events.find((event) => event.type === "redone");

      if (redone && redone.type === "redone") {
        applyLayoutTransaction(redone.txId, "redo");
      }

      applyHistoryEvent(batch);
    } catch (error) {
      console.error("Failed to redo:", error);
      addToast("Failed to redo", { variant: "error" });
    }
  }, [addToast, applyHistoryEvent, applyLayoutTransaction]);

  useEffect(() => {
    const isEditableTarget = (target: EventTarget | null) => {
      const element = target as HTMLElement | null;

      return (
        !!element &&
        (element.tagName === "INPUT" ||
          element.tagName === "TEXTAREA" ||
          element.isContentEditable)
      );
    };

    const handleKeyDown = (event: KeyboardEvent) => {
      if (
        !config?.id ||
        isEditableTarget(event.target) ||
        !(event.ctrlKey || event.metaKey)
      ) {
        return;
      }

      const key = event.key.toLowerCase();

      if (key === "z") {
        event.preventDefault();

        if (event.shiftKey) {
          void redo();
        } else {
          void undo();
        }
      } else if (key === "y") {
        event.preventDefault();
        void redo();
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [config?.id, redo, undo]);

  const openChip = useCallback(
    async (defId: ChipDefId) => {
      if (openDefIdValue === defId) {
        return;
      }

      if (!defs.some((def) => def.id === defId)) {
        addToast("That chip definition no longer exists", {
          variant: "error",
        });
        return;
      }
      
      const scope: Scope = { type: "chip", defId };
      
      try {
        const batch = await submitCommands([
          { type: "open_scope", scope },
        ]);
        
        const rejected = batch.events.find(
          (event) => event.type === "rejected",
        );
        
        if (rejected && rejected.type === "rejected") {
          addToast(describeRejection(rejected.reason), { variant: "error" });
          return;
        }

        const opened = batch.events.find(
          (event) =>
            event.type === "scope_opened" &&
          event.scope.type === "chip" &&
          event.scope.defId === defId,
        );

        if (!opened || opened.type !== "scope_opened") {
          addToast("Opening the chip was not confirmed", { variant: "error" });
          return;
        }

        setOpenDefId(defId);
        setPendingPinId(null);
        warnedDefId.current = null;
        setSubscriptions(await getSubscriptions());
      } catch (error) {
        console.error("Failed to open chip:", error);
        addToast("Failed to open chip", { variant: "error" });
      }
    },
    [addToast, defs, openDefIdValue],
  );

  const closeChip = useCallback(async () => {
    if (!openDefIdValue) {
      return;
    }

    const scope: Scope = { type: "chip", defId: openDefIdValue };

    try {
      const batch = await submitCommands([{ type: "close_scope", scope }]);

      const rejected = batch.events.find(
        (event) => event.type === "rejected",
      );

      if (rejected && rejected.type === "rejected") {
        addToast(describeRejection(rejected.reason), { variant: "error" });
        return;
      }

      const closed = batch.events.find(
        (event) => event.type === "scope_closed",
      );

      if (!closed || closed.type !== "scope_closed") {
        addToast("Closing the chip was not confirmed", {
          variant: "error",
        });
        return;
      }

      setOpenDefId(null);
      setPendingPinId(null);
      warnedDefId.current = null;
      setSubscriptions(await getSubscriptions());
    } catch (error) {
      console.error("Failed to close chip:", error);
      addToast("Failed to close chip", { variant: "error" });
    }
  }, [addToast, openDefIdValue]);

  const newChip = useCallback(async () => {
    if (openDefIdValue) {
      await closeChip();
    }

    const chipIds = rootChips.map((chip) => chip.id);

    if (chipIds.length > 0) {
      try {
        const batch = await submitCommands(
          chipIds.map((chipId) => ({
            type: "remove_chip" as const,
            scope: ROOT_SCOPE,
            chipId,
          })),
        );

        const rejected = batch.events.find(
          (event) => event.type === "rejected",
        );

        if (rejected && rejected.type === "rejected") {
          addToast(describeRejection(rejected.reason), { variant: "error" });
        } else {
          recordLayoutTx(batch.batchId, [
            {
              scope: ROOT_SCOPE,
              removedChips: rootChips,
              removedWires: rootWires,
            },
          ]);
        }
      } catch (error) {
        console.error("Failed to clear the workspace:", error);
        addToast("Failed to start a new chip", { variant: "error" });
        return;
      }
    }

    setRootChips([]);
    setRootWires([]);
    setPendingPinId(null);
  }, [
    addToast,
    closeChip,
    openDefIdValue,
    recordLayoutTx,
    rootChips,
    rootWires,
  ]);

  const saveChip = useCallback(
    async (name: string): Promise<ChipDefId | null> => {
      const trimmed = name.trim();

      if (!trimmed) {
        addToast("Enter a chip name before saving", { variant: "error" });
        return null;
      }

      if (openDefIdValue) {
        addToast("Return to the top level to save a chip", {
          variant: "error",
        });
        return null;
      }

      if (defs.find((c => c.name == name))) {
        addToast(`Chip with name '${name}' already exists`, { variant: "error" });
        return null;
      }

      const boundaryPins = rootChips.sort((a, b) => a.y - b.y).flatMap((chip) => {
        if (chip.kind === "in1") {
          return chip.pins.filter(
            (pin) => pin.dir === "Out" || pin.dir === "InOut",
          );
        }

        if (chip.kind === "out1") {
          return chip.pins.filter(
            (pin) => pin.dir === "In" || pin.dir === "InOut",
          );
        }

        return [];
      });

      if (boundaryPins.length === 0) {
        addToast("Add an IN and OUT chip to define the saved chip's pins", {
          variant: "error",
        });
        return null;
      }

      try {
        const batch = await submitCommands([
          {
            type: "save_chip",
            scope: ROOT_SCOPE,
            name: trimmed,
            pinOrder: boundaryPins.map((pin) => pin.id),
          },
        ]);

        const rejected = batch.events.find(
          (event) => event.type === "rejected",
        );

        if (rejected && rejected.type === "rejected") {
          addToast(describeRejection(rejected.reason), { variant: "error" });
          return null;
        }

        const saved = batch.events.find(
          (event) => event.type === "def_saved",
        );

        if (!saved || saved.type !== "def_saved") {
          addToast("Chip definition was not confirmed", { variant: "error" });
          return null;
        }

        const definition: ChipViewDef = {
          id: saved.defId,
          name: saved.name,
          isPrimitive: false,
          version: saved.version,
          color: colorFromKey(trimmed),
          pins: saved.pins.map((pin) => ({ id: pin.id, dir: pin.dir })),
          layout: {
            instances: rootChips.map((chip) => ({
              ...chip,
              pins: chip.pins.map((pin) => ({ ...pin })),
            })),
            wires: rootWires
              .filter((wire) => !wire.pending)
              .map((wire) => ({ ...wire })),
            bounds: computeBounds(rootChips, defLookup),
          },
        };

        setDefs((prev) => [
          ...prev.filter((def) => def.id !== definition.id),
          definition,
        ]);
        addToast(`Saved chip "${saved.name}"`, { variant: "success" });
        return saved.defId;
      } catch (error) {
        console.error("Failed to save chip:", error);
        addToast("Failed to save chip", { variant: "error" });
        return null;
      }
    },
    [addToast, defLookup, openDefIdValue, rootChips, rootWires],
  );

  const buildProjectView = useCallback(
    (): ProjectView => ({
      root: {
        instances: rootChips,
        wires: rootWires.filter((wire) => !wire.pending),
      },
      defs: defs.map((def) => ({
        ...def,
        layout: {
          ...def.layout,
          wires: def.layout.wires.filter((wire) => !wire.pending),
        },
      })),
      camera: {
        x: world.camera.x,
        y: world.camera.y,
        zoom: world.camera.zoom,
      },
    }),
    [defs, rootChips, rootWires, world.camera],
  );

  const buildProjectViewRef = useRef(buildProjectView);
  buildProjectViewRef.current = buildProjectView;

  const saveProject = useCallback(async () => {
    const projectId = config?.id;

    if (!projectId) {
      addToast("Open a project before saving", { variant: "error" });
      return;
    }

    try {
      await saveProjectFile(projectId, buildProjectView());
      addToast("Project saved", { variant: "success" });
    } catch (error) {
      console.error("Failed to save project:", error);
      addToast("Failed to save project", { variant: "error" });
    }
  }, [addToast, buildProjectView, config?.id]);

  const exportChip = useCallback(
    async (defId: ChipDefId) => {
      const def = defs.find((candidate) => candidate.id === defId);

      if (!def) {
        addToast("That chip definition no longer exists", { variant: "error" });
        return;
      }

      const views = collectViewDefs(defs, defId);

      if (views.length === 0) {
        addToast("Could not gather the chip's layout data", {
          variant: "error",
        });
        return;
      }

      try {
        const path = await saveFileDialog({
          title: "Export chip",
          defaultPath: `${def.name.replace(/[\\/:*?"<>|]/g, "-")}.chip.json`,
          filters: [{ name: "OpenSignal chip", extensions: ["json"] }],
        });

        if (!path) {
          return;
        }

        await exportChipFile(defId, views, path);
        addToast(`Exported chip "${def.name}"`, { variant: "success" });
      } catch (error) {
        console.error("Failed to export chip:", error);
        addToast("Failed to export chip", { variant: "error" });
      }
    },
    [addToast, defs],
  );

  const importChip = useCallback(async () => {
    try {
      const path = await openFileDialog({
        title: "Import chip",
        multiple: false,
        directory: false,
        filters: [{ name: "OpenSignal chip", extensions: ["json"] }],
      });

      if (!path || Array.isArray(path)) {
        return;
      }

      const imported = await importChipFile(path);

      if (imported.defs.length === 0) {
        addToast("The chip file did not contain any definitions", {
          variant: "error",
        });
        return;
      }

      setDefs((previous) => {
        const existing = new Set(previous.map((def) => def.id));
        const additions = imported.defs
          .map((entry) => ({
            ...entry.view,
            name: entry.name,
            version: entry.version,
          }))
          .filter((view) => !existing.has(view.id));

        return additions.length > 0 ? [...previous, ...additions] : previous;
      });

      const root = imported.defs.find(
        (entry) => entry.defId === imported.rootDefId,
      );

      addToast(`Imported chip "${root?.name ?? "chip"}"`, {
        variant: "success",
      });
    } catch (error) {
      console.error("Failed to import chip:", error);
      addToast("Failed to import chip", { variant: "error" });
    }
  }, [addToast]);

  useEffect(() => {
    const projectId = config?.id;

    if (!projectId || autosaveProjectId.current !== projectId) {
      return;
    }

    const timer = window.setTimeout(() => {
      if (autosaveProjectId.current !== projectId) {
        return;
      }

      saveProjectFile(projectId, buildProjectViewRef.current()).catch(
        (error) => {
          console.error("Failed to autosave project:", error);
        },
      );
    }, AUTOSAVE_DELAY_MS);

    return () => window.clearTimeout(timer);
  }, [config?.id, defs, rootChips, rootWires, world.camera]);

  useEffect(() => {
    const flushAutosave = () => {
      if (document.visibilityState !== "hidden") {
        return;
      }

      const projectId = config?.id;

      if (!projectId || autosaveProjectId.current !== projectId) {
        return;
      }

      saveProjectFile(projectId, buildProjectViewRef.current()).catch(
        (error) => {
          console.error("Failed to autosave project:", error);
        },
      );
    };

    document.addEventListener("visibilitychange", flushAutosave);

    return () =>
      document.removeEventListener("visibilitychange", flushAutosave);
  }, [config?.id]);

  const value = useMemo<ChipsContextValue>(
    () => ({
      chips,
      wires,
      defs,
      pinValues,
      netValues,
      subscriptions,
      pendingPinId,
      activeScope,
      openDef,
      simState,
      canUndo: history.canUndo,
      canRedo: history.canRedo,
      placeChip,
      removeChip,
      moveChip,
      openChip,
      closeChip,
      connectPin,
      disconnectWire,
      setInput,
      toggleInput,
      setSimSpeed,
      stepSim,
      undo,
      redo,
      newChip,
      saveChip,
      saveProject,
      exportChip,
      importChip,
    }),
    [
      chips,
      wires,
      defs,
      pinValues,
      netValues,
      subscriptions,
      pendingPinId,
      activeScope,
      openDef,
      simState,
      history.canUndo,
      history.canRedo,
      placeChip,
      removeChip,
      moveChip,
      openChip,
      closeChip,
      connectPin,
      disconnectWire,
      setInput,
      toggleInput,
      setSimSpeed,
      stepSim,
      undo,
      redo,
      newChip,
      saveChip,
      saveProject,
      exportChip,
      importChip,
    ],
  );

  return (
    <ChipsContext.Provider value={value}>{children}</ChipsContext.Provider>
  );
};

const useChips = () => {
  const context = useContext(ChipsContext);

  if (!context) {
    throw new Error("useChips must be used within a ChipsProvider");
  }

  return context;
};

export { ChipsProvider, useChips };
