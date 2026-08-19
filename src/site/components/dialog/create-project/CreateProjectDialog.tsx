import { useState, SubmitEvent } from "react";
import styles from "./CreateProjectDialog.module.css";

interface CreateProjectDialogProps {
  isOpen: boolean;
  onCreate: (projectName: string) => void;
  onCancel: () => void;
}

const CreateProjectDialog = ({
  isOpen,
  onCreate,
  onCancel,
}: CreateProjectDialogProps) => {
  const [projectName, setProjectName] = useState("");

  if (!isOpen) return null;

  const trimmedName = projectName.trim();

  const handleSubmit = (e: SubmitEvent) => {
    e.preventDefault();
    if (!trimmedName) return;
    onCreate(trimmedName);
    setProjectName("");
  };

  const handleCancel = () => {
    setProjectName("");
    onCancel();
  };

  return (
    <div className={styles.overlay} role="presentation" onClick={handleCancel}>
      <div
        className={styles.dialog}
        role="dialog"
        aria-modal="true"
        aria-labelledby="create-project-title"
        onClick={(e) => e.stopPropagation()}
      >
        <form onSubmit={handleSubmit}>
          <h2 id="create-project-title" className={styles.title}>
            Create new project
          </h2>

          <div className={styles.field}>
            <label htmlFor="project-name" className={styles.label}>
              Project name
            </label>
            <input
              id="project-name"
              type="text"
              className={styles.input}
              value={projectName}
              onChange={(e) => setProjectName(e.target.value)}
              placeholder="e.g. Calculator"
              autoFocus
            />
          </div>

          <div className={styles.actions}>
            <button
              type="button"
              className={styles.cancelButton}
              onClick={handleCancel}
            >
              Cancel
            </button>
            <button
              type="submit"
              className={styles.createButton}
              disabled={!trimmedName}
            >
              Create
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};

export default CreateProjectDialog;
