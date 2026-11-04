import {
  createContext,
  ReactNode,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
} from "react";
import type {
  ChipDefId,
  ChipInstId,
  ChipKind,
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
  ViewPin,
  WireView,
} from "@/types/view";
import { useToast } from "@/site/providers/ToastProvider";
import {
  getSubscriptions,
  onSimEvents,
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
  placeChip: (kind: ChipKind) => Promise<void>;
  connectPin: (pinId: PinId) => Promise<void>;
  disconnectWire: (wireId: WireId) => Promise<void>;
  setInput: (pinId: PinId, value: LogicValue) => Promise<void>;
  toggleInput: (chipId: ChipInstId) => Promise<void>;
  saveChip: (name: string) => Promise<ChipDefId | null>;
}

const ChipsContext = createContext<ChipsContextValue | null>(null);

const GRID_SIZE = 50;
const PLACEMENT_STAGGER = 30;
const ROOT_SCOPE: Scope = { type: "root" };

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
    case "unknown_def":
      return "That chip definition no longer exists";
    case "unknown_pin":
      return "That pin no longer exists";
    case "unknown_wire":
      return "That wire no longer exists";
    case "not_supported":
      return reason.detail;
    case "validation":
      return "That connection is not valid";
    default:
      return `Could not update the circuit (${reason.type
        .split("_")
        .join(" ")})`;
  }
};

const isBitHigh = (value: LogicValue | undefined) =>
  typeof value === "object" && value !== null && "Bit" in value && value.Bit;

const ChipsProvider = ({ children }: { children: ReactNode }) => {
  const [chips, setChips] = useState<ChipViewInst[]>([]);
  const [wires, setWires] = useState<WireView[]>([]);
  const [defs, setDefs] = useState<ChipViewDef[]>([]);
  const [pinValues, setPinValues] = useState<Record<PinId, LogicValue>>({});
  const [netValues, setNetValues] = useState<Record<NetId, LogicValue>>({});
  const [subscriptions, setSubscriptions] =
    useState<SubscriptionSnapshot | null>(null);
  const [pendingPinId, setPendingPinId] = useState<PinId | null>(null);
  const { world } = useWorld();
  const { addToast } = useToast();
  const defLookup = useMemo(() => buildChipDefLookup(defs), [defs]);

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

      const pins: Record<PinId, LogicValue> = {};
      const nets: Record<NetId, LogicValue> = {};

      for (const event of batch.events) {
        if (event.type === "set_pin") {
          pins[event.pinId] = event.value;
        } else if (event.type === "set_net") {
          nets[event.netId] = event.value;
        } else if (event.type === "wire_added") {
          setWires((prev) => {
            const existing = prev.find((wire) => wire.id === event.wireId);

            if (existing) {
              if (!existing.pending) {
                return prev;
              }

              return prev.map((wire) =>
                wire.id === event.wireId ? { ...wire, pending: false } : wire,
              );
            }

            return [
              ...prev,
              {
                id: event.wireId,
                fromPin: event.fromPin,
                toPin: event.toPin,
              },
            ];
          });
        } else if (
          event.type === "wire_removed" ||
          event.type === "wire_rejected"
        ) {
          setWires((prev) =>
            prev.filter((wire) => wire.id !== event.wireId),
          );
        }
      }

      if (Object.keys(pins).length > 0) {
        setPinValues((prev) => ({ ...prev, ...pins }));
      }

      if (Object.keys(nets).length > 0) {
        setNetValues((prev) => ({ ...prev, ...nets }));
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

      try {
        const batch = await submitCommands([
          {
            type: "add_chip",
            scope: ROOT_SCOPE,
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

        setChips((prev) => [...prev, { id: chipId, kind, x, y, pins }]);
      } catch (error) {
        console.error("Failed to place chip:", error);
        addToast("Failed to place chip", { variant: "error" });
      }
    },
    [addToast, chips.length, defLookup, world],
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

      setPendingPinId(null);
      setWires((prev) => [
        ...prev,
        { id: wireId, fromPin: fromPin.id, toPin: toPin.id, pending: true },
      ]);

      const removeOptimisticWire = () =>
        setWires((prev) => prev.filter((wire) => wire.id !== wireId));

      try {
        const batch = await submitCommands([
          {
            type: "connect",
            scope: ROOT_SCOPE,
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

        setWires((prev) =>
          prev.map((wire) =>
            wire.id === wireId ? { ...wire, pending: false } : wire,
          ),
        );
      } catch (error) {
        removeOptimisticWire();
        console.error("Failed to connect pins:", error);
        addToast("Failed to connect pins", { variant: "error" });
      }
    },
    [addToast, chips, pendingPinId],
  );

  const disconnectWire = useCallback(
    async (wireId: WireId) => {
      try {
        const batch = await submitCommands([
          { type: "disconnect", scope: ROOT_SCOPE, wireId },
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

        setWires((prev) => prev.filter((wire) => wire.id !== wireId));
        setPendingPinId(null);
      } catch (error) {
        console.error("Failed to remove wire:", error);
        addToast("Failed to remove wire", { variant: "error" });
      }
    },
    [addToast],
  );

  const setInput = useCallback(
    async (pinId: PinId, value: LogicValue) => {
      try {
        const batch = await submitCommands([
          { type: "set_input", scope: ROOT_SCOPE, pinId, value },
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

        setPinValues((prev) => ({ ...prev, [pinId]: confirmed.value }));
      } catch (error) {
        console.error("Failed to set input:", error);
        addToast("Failed to set input", { variant: "error" });
      }
    },
    [addToast],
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

  const saveChip = useCallback(
    async (name: string): Promise<ChipDefId | null> => {
      const trimmed = name.trim();

      if (!trimmed) {
        addToast("Enter a chip name before saving", { variant: "error" });
        return null;
      }

      const boundaryPins = chips.flatMap((chip) => {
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
          color: "#5b8def",
          pins: saved.pins.map((pin) => ({ id: pin.id, dir: pin.dir })),
          layout: {
            instances: chips.map((chip) => ({
              ...chip,
              pins: chip.pins.map((pin) => ({ ...pin })),
            })),
            wires: wires
              .filter((wire) => !wire.pending)
              .map((wire) => ({ ...wire })),
            bounds: computeBounds(chips, defLookup),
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
    [addToast, chips, defLookup, wires],
  );

  const value = useMemo<ChipsContextValue>(
    () => ({
      chips,
      wires,
      defs,
      pinValues,
      netValues,
      subscriptions,
      pendingPinId,
      placeChip,
      connectPin,
      disconnectWire,
      setInput,
      toggleInput,
      saveChip,
    }),
    [
      chips,
      wires,
      defs,
      pinValues,
      netValues,
      subscriptions,
      pendingPinId,
      placeChip,
      connectPin,
      disconnectWire,
      setInput,
      toggleInput,
      saveChip,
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
