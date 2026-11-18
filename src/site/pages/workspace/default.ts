import type { ChipDefId, ChipKind } from "@/types/protocol";

type ChipTrayItem = {
  name: string;
  description?: string;
  kind?: ChipKind;
  defId?: ChipDefId;
};

type ChipTrayCategory = {
  id: string;
  label: string;
  items: ChipTrayItem[];
};

const DEFAULT_TRAY_CATEGORIES: ChipTrayCategory[] = [
  {
    id: "input-output",
    label: "Input / Output",
    items: [
      { name: "IN", kind: "in1" },
      { name: "OUT", kind: "out1" },
      { name: "7-Segment", kind: "seg7" },
      { name: "CLOCK", kind: "clock" },
    ],
  },
  {
    id: "basic-gates",
    label: "Basic Gates",
    items: [
      { name: "AND", kind: "and" },
      { name: "OR", kind: "or" },
      { name: "NOT", kind: "not" },
      { name: "NAND", kind: "nand" },
      { name: "NOR", kind: "nor" },
      { name: "XOR", kind: "xor" },
      { name: "XNOR", kind: "xnor" },
    ],
  },
  {
    id: "buses",
    label: "Buses",
    items: [
      { name: "Splitter (4-bit)", kind: "splitter" },
      { name: "Merger (4-bit)", kind: "merger" },
    ],
  },
  {
    id: "my-chips",
    label: "My Chips",
    items: [],
  },
];

export { type ChipTrayItem, type ChipTrayCategory, DEFAULT_TRAY_CATEGORIES };
