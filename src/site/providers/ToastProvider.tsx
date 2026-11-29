import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import Toast, { type ToastVariant } from "../components/toast/Toast";
import styles from "../components/toast/Toast.module.css";

export interface AddToastOptions {
  variant?: ToastVariant;
  title?: string;
  duration?: number;
}

interface ToastItem extends Required<
  Pick<AddToastOptions, "variant" | "duration">
> {
  id: string;
  title?: string;
  message: string;
}

interface ToastContextValue {
  addToast: (message: string, options?: AddToastOptions) => string;
  removeToast: (id: string) => void;
}

const ToastContext = createContext<ToastContextValue | null>(null);

let toastCounter = 0;
const nextId = () => `toast-${Date.now()}-${toastCounter++}`;

export function ToastProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  const removeToast = useCallback((id?: string) => {
    setToasts((current) => current.filter((t) => t.id !== id));
  }, []);

  const addToast = useCallback(
    (message: string, options: AddToastOptions = {}) => {
      const id = nextId();
      const { variant = "info", title, duration = 5000 } = options;

      setToasts((current) => [
        ...current,
        { id, message, variant, title, duration },
      ]);
      return id;
    },
    [],
  );

  const value = useMemo(
    () => ({ addToast, removeToast }),
    [addToast, removeToast],
  );

  return (
    <ToastContext.Provider value={value}>
      {children}
      <div className={styles.container} aria-label="Notifications">
        {toasts.map((t) => (
          <Toast
            key={t.id}
            id={t.id}
            variant={t.variant}
            title={t.title}
            message={t.message}
            duration={t.duration}
            onClose={removeToast}
          />
        ))}
      </div>
    </ToastContext.Provider>
  );
}

export function useToast() {
  const ctx = useContext(ToastContext);
  if (!ctx) {
    throw new Error("useToast must be used within a ToastProvider");
  }
  return ctx;
}
