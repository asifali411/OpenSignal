import { ChevronUp, MoreHorizontal } from "lucide-react";
import styles from "../../Workspace.module.css";
import { ChipTrayItem, DEFAULT_TRAY_CATEGORIES } from "../../default";
import { useToast } from "@/site/providers/ToastProvider";
import { useChips } from "@/sim/render/chips";
import { useEffect, useMemo, useRef } from "react";

const ChipTray = ({
  openCategoryId,
  setOpenCategoryId,
}: {
  openCategoryId: string | null;
  setOpenCategoryId: (id: string | null) => void;
}) => {
  const trayRef = useRef<HTMLDivElement>(null);
  const { addToast } = useToast();
  const { defs, placeChip } = useChips();

  const categories = useMemo(
    () =>
      DEFAULT_TRAY_CATEGORIES.map((category) =>
        category.id === "my-chips"
          ? {
              ...category,
              items: defs.map((def) => ({
                name: def.name,
                defId: def.id,
              })),
            }
          : category,
      ),
    [defs],
  );

  const handleItemSelect = (_categoryLabel: string, item: ChipTrayItem) => {
    if (item.defId) {
      void placeChip({ custom: item.defId });
      return;
    }

    if (!item.kind) {
      addToast(`${item.name} is not available yet`, { variant: "info" });
      return;
    }

    void placeChip(item.kind);
  };

  const toggleCategory = (id: string) => {
    setOpenCategoryId(openCategoryId === id ? null : id);
  };

  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (trayRef?.current && !trayRef.current.contains(event.target as Node)) {
        setOpenCategoryId(null);
      }
    };

    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, []);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpenCategoryId(null);
    };

    document.addEventListener("keydown", handleKeyDown);
    return () => document.removeEventListener("keydown", handleKeyDown);
  }, []);

  return (
    <footer className={styles.chipTray} ref={trayRef}>
      <button type="button" className={styles.chipTray__categoryBtn}>
        <MoreHorizontal />
      </button>
      {categories.map((category) => {
        const isOpen = openCategoryId === category.id;

        return (
          <div key={category.id} className={styles.chipTray__group}>
            {isOpen && (
              <div className={styles.chipTray__dropdown} role="menu">
                {category.items.length === 0 ? (
                  <div className={styles.chipTray__dropdownEmpty}>
                    No chips saved yet
                  </div>
                ) : (
                  category.items.map((item) => (
                    <button
                      key={item.defId ?? item.name}
                      type="button"
                      role="menuitem"
                      className={styles.chipTray__dropdownItem}
                      onClick={() => handleItemSelect(category.label, item)}
                    >
                      {item.name}
                    </button>
                  ))
                )}
              </div>
            )}

            <button
              type="button"
              className={`${styles.chipTray__categoryBtn} ${
                isOpen ? styles.chipTray__categoryBtnActive : ""
              }`}
              aria-expanded={isOpen}
              onClick={() => toggleCategory(category.id)}
            >
              <span>{category.label}</span>
              <ChevronUp
                strokeWidth={1.5}
                size={14}
                className={`${styles.chipTray__chevron} ${
                  isOpen ? styles.chipTray__chevronOpen : ""
                }`}
              />
            </button>
          </div>
        );
      })}
    </footer>
  );
};

export default ChipTray;
