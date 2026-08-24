import { useState, SubmitEvent, ChangeEvent } from "react";
import styles from "./CreateProjectDialog.module.css";
import { useProject } from "@/site/providers/ProjectProvider";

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
  const { hasProject } = useProject();

  if (!isOpen) return null;

  const trimmedName = projectName.trim();
  const disableCreateButton = !trimmedName || hasProject(trimmedName);

  const handleSubmit = (e: SubmitEvent<HTMLFormElement>) => {
    e.preventDefault();

    if (!trimmedName || hasProject(trimmedName)) return;

    onCreate(trimmedName);
    setProjectName("");
  };

  const handleCancel = () => {
    setProjectName("");
    onCancel();
  };

  const handleChange = (e: ChangeEvent<HTMLInputElement>) => {
    setProjectName(e.target.value);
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
              onChange={handleChange}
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
              disabled={disableCreateButton}
              title={
                !trimmedName
                  ? "Enter a project name"
                  : hasProject(trimmedName)
                    ? "A project with this name already exists"
                    : undefined
              }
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
