type ChipTrayItem = {
  name: string;
  description?: string;
};

type ChipTrayCategory = {
  id: string
  label: string;
  items: ChipTrayItem[];
};

const DEFAULT_TRAY_CATEGORIES: ChipTrayCategory[] = [
  {
    id: "basic-gates",
    label: "Basic Gates",
    items: [{ name: "AND" }, { name: "OR" }, { name: "NOT" }, { name: "NAND" }],
  },
  {
    id: "input-output",
    label: "Input / Output",
    items: [{ name: "IN" }, { name: "OUT" }, { name: "LED" }],
  },
  {
    id: "my-chips",
    label: "My Chips",
    items: [],
  }
];

export {
  type ChipTrayItem,
  type ChipTrayCategory,
  DEFAULT_TRAY_CATEGORIES
};