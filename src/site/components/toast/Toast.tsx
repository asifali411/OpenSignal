import { useEffect, useRef, useState, useCallback } from "react";
import styles from "./Toast.module.css";
import {
  CheckCircle2,
  AlertTriangle,
  AlertCircle,
  AlertOctagon,
} from "lucide-react";

export type ToastVariant = "success" | "warning" | "error" | "info";

export interface ToastProps {
  id?: string;
  variant?: ToastVariant;
  title?: string;
  message: string;
  duration?: number;
  onClose?: (id?: string) => void;
}

const ICONS = {
  success: <CheckCircle2 />,
  warning: <AlertTriangle />,
  error: <AlertOctagon />,
  info: <AlertCircle />,
};

export default function Toast({
  id,
  variant = "info",
  title,
  message,
  duration = 5000,
  onClose,
}: ToastProps) {
  const [exiting, setExiting] = useState(false);
  const timeoutRef = useRef<ReturnType<typeof setTimeout>>(0);

  const close = useCallback(() => {
    setExiting(true);
    window.setTimeout(() => onClose?.(id), 180);
  }, [id, onClose]);

  useEffect(() => {
    if (duration <= 0) return;
    timeoutRef.current = setTimeout(close, duration);
    return () => clearTimeout(timeoutRef.current);
  }, [duration, close]);

  const pause = () => clearTimeout(timeoutRef.current);
  const resume = () => {
    if (duration > 0) {
      timeoutRef.current = setTimeout(close, duration);
    }
  };

  return (
    <div
      role={variant === "error" || variant === "warning" ? "alert" : "status"}
      aria-live={
        variant === "error" || variant === "warning" ? "assertive" : "polite"
      }
      aria-atomic="true"
      className={`${styles.toast} ${styles[variant]} ${exiting ? styles.exiting : ""}`}
      onMouseEnter={pause}
      onMouseLeave={resume}
    >
      <span className={styles.icon}>{ICONS[variant]}</span>

      <div className={styles.content}>
        {title && <p className={styles.title}>{title}</p>}
        <p className={styles.message}>{message}</p>
      </div>

      <button
        type="button"
        className={styles.closeButton}
        aria-label="Dismiss notification"
        onClick={close}
      >
        <svg viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <path
            d="M4 4l8 8M12 4l-8 8"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
          />
        </svg>
      </button>

      {duration > 0 && !exiting && (
        <span
          className={styles.progress}
          style={{ animationDuration: `${duration}ms` }}
        />
      )}
    </div>
  );
}
