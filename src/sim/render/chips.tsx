import {
  createContext,
  ReactNode,
  useCallback,
  useContext,
  useMemo,
  useState,
} from "react";
import type { ChipKind, RejectReason, Scope } from "@/types/protocol";
import type { ChipViewInst } from "@/types/view";
import { useToast } from "@/site/providers/ToastProvider";
import { submitCommands } from "../bridge";
import { useWorld } from "./world";

interface ChipsContextValue {
  chips: ChipViewInst[];
  placeChip: (kind: ChipKind) => Promise<void>;
}

const ChipsContext = createContext<ChipsContextValue | null>(null);

const GRID_SIZE = 50;
const PLACEMENT_STAGGER = 30;
const ROOT_SCOPE: Scope = { type: "root" };

const snapToGrid = (value: number) =>
  Math.round(value / GRID_SIZE) * GRID_SIZE;

const describeRejection = (reason: RejectReason): string => {
  switch (reason.type) {
    case "duplicate_chip":
      return "A chip with this ID already exists";
    case "not_supported":
      return reason.detail;
    default:
      return `Could not place chip (${reason.type.split("_").join(" ")})`;
  }
};

const ChipsProvider = ({ children }: { children: ReactNode }) => {
  const [chips, setChips] = useState<ChipViewInst[]>([]);
  const { world } = useWorld();
  const { addToast } = useToast();

  const placeChip = useCallback(
    async (kind: ChipKind) => {
      const chipId = crypto.randomUUID();
      const stagger = (chips.length % 5) * PLACEMENT_STAGGER;
      const x = snapToGrid(world.camera.x + stagger);
      const y = snapToGrid(world.camera.y + stagger);

      try {
        const batch = await submitCommands([
          { type: "add_chip", scope: ROOT_SCOPE, chipId, kind },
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

        setChips((prev) => [...prev, { id: chipId, kind, x, y }]);
      } catch (error) {
        console.error("Failed to place chip:", error);
        addToast("Failed to place chip", { variant: "error" });
      }
    },
    [addToast, chips.length, world],
  );

  const value = useMemo<ChipsContextValue>(
    () => ({
      chips,
      placeChip,
    }),
    [chips, placeChip],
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
