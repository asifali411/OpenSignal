type GridType = "line" | "dot" | null;

type Config = {
  id: string;
  name: string;
  createdAt: string,
  lastSavedAt: string,
  pref: {
    grid: GridType
  },
};

export {
  type Config,
  type GridType,
};