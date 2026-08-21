import { ChevronUp, MoreHorizontal } from "lucide-react";
import styles from "../../Workspace.module.css";
import { ChipTrayItem, DEFAULT_TRAY_CATEGORIES } from "../../default";
import { useToast } from "../../../../providers/ToastProvider";

const ChipTray = ({
  trayRef,
  openCategoryId,
  setOpenCategoryId,
}: {
  trayRef?: React.Ref<HTMLElement>;
  openCategoryId: string | null;
  setOpenCategoryId: (id: string | null) => void,
}) => {


  const { addToast } = useToast();

  const handleItemSelect = (_categoryLabel: string, item: ChipTrayItem) => {
    // TODO: wire this into placement-on-canvas logic
    addToast(`${item.name} selected`, { variant: "info" });
    setOpenCategoryId(null);
  };

  const toggleCategory = (id: string) => {
    setOpenCategoryId((openCategoryId === id ? null : id));
  };

  return (
    <footer className={styles.chipTray} ref={trayRef}>
      <button type="button" className={styles.chipTray__categoryBtn}>
        <MoreHorizontal />
      </button>
      {DEFAULT_TRAY_CATEGORIES.map((category) => {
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
                      key={item.name}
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
