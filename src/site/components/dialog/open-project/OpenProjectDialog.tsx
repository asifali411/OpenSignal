import React, { useEffect, useMemo, useRef, useState } from 'react';
import styles from './OpenProjectDialog.module.css';
import {
  Search,
  X,
} from "lucide-react";

export interface CircuitProject {
  id: string;
  name: string;
  lastSavedAt: string;
  componentCount: number;
}

interface OpenProjectDialogProps {
  isOpen: boolean;
  onClose: () => void;
  onOpenProject: (projectId: string) => void;
}

const MOCK_PROJECTS: CircuitProject[] = [
  {
    id: "proj-001",
    name: "Half Adder",
    lastSavedAt: "2026-08-20T14:32:00Z",
    componentCount: 12,
  },
  {
    id: "proj-002",
    name: "Full Adder",
    lastSavedAt: "2026-08-20T14:32:00Z",
    componentCount: 12,
  },
];

function formatDate(iso: string): string {
  const date = new Date(iso);
  return date.toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });
}

export default function OpenProjectDialog({ isOpen, onClose, onOpenProject }: OpenProjectDialogProps) {
  const [query, setQuery] = useState('');
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLUListElement>(null);

  const filteredProjects = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return MOCK_PROJECTS;
    return MOCK_PROJECTS.filter((p) => p.name.toLowerCase().includes(q));
  }, [query]);

  useEffect(() => {
    if (isOpen) {
      setQuery('');
      setSelectedId(null);
      const timer = setTimeout(() => searchInputRef.current?.focus(), 0);
      return () => clearTimeout(timer);
    }
  }, [isOpen]);

  useEffect(() => {
    if (!isOpen) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        onClose();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [isOpen, onClose]);

  if (!isOpen) return null;

  const handleOpen = (id: string | null) => {
    if (!id) return;
    onOpenProject(id);
  };

  const handleListKeyDown = (e: React.KeyboardEvent<HTMLUListElement>) => {
    if (filteredProjects.length === 0) return;
    const currentIndex = filteredProjects.findIndex((p) => p.id === selectedId);

    if (e.key === 'ArrowDown') {
      e.preventDefault();
      const nextIndex = currentIndex < filteredProjects.length - 1 ? currentIndex + 1 : 0;
      setSelectedId(filteredProjects[nextIndex].id);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      const prevIndex = currentIndex > 0 ? currentIndex - 1 : filteredProjects.length - 1;
      setSelectedId(filteredProjects[prevIndex].id);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      handleOpen(selectedId ?? filteredProjects[0]?.id ?? null);
    }
  };

  return (
    <div className={styles.overlay} onMouseDown={onClose} role="presentation">
      <div
        className={styles.dialog}
        role="dialog"
        aria-modal="true"
        aria-labelledby="open-project-title"
        onMouseDown={(e) => e.stopPropagation()}
      >
        <header className={styles.header}>
          <h2 id="open-project-title" className={styles.title}>
            Open project
          </h2>
          <button
            type="button"
            className={styles.closeButton}
            onClick={onClose}
            aria-label="Close dialog"
          >
            <X size={14} />
          </button>
        </header>

        <div className={styles.searchRow}>
          <Search size={14}/>
          <input
            ref={searchInputRef}
            type="text"
            className={styles.searchInput}
            placeholder="Search projects..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            aria-label="Search projects"
          />
        </div>

        <div className={styles.listContainer}>
          {filteredProjects.length === 0 ? (
            <div className={styles.emptyState}>
              <p className={styles.emptyTitle}>No matching projects</p>
              <p className={styles.emptySubtitle}>Try a different search term.</p>
            </div>
          ) : (
            <ul
              className={styles.list}
              ref={listRef}
              role="listbox"
              tabIndex={0}
              aria-activedescendant={selectedId ?? undefined}
              onKeyDown={handleListKeyDown}
            >
              {filteredProjects.map((project) => {
                const isSelected = project.id === selectedId;
                return (
                  <li
                    id={project.id}
                    key={project.id}
                    role="option"
                    tabIndex={0}
                    aria-selected={isSelected}
                    className={`${styles.listItem} ${isSelected ? styles.listItemSelected : ''}`}
                    onClick={() => setSelectedId(project.id)}
                    onDoubleClick={() => handleOpen(project.id)}
                  >
                    <span className={styles.itemMarker} aria-hidden="true" />
                    <div className={styles.itemContent}>
                      <span className={styles.itemName}>{project.name}</span>
                      <span className={styles.itemMeta}>
                        {project.componentCount} components · {formatDate(project.lastSavedAt)}
                      </span>
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
        </div>

        <footer className={styles.footer}>
          <span className={styles.footerCount}>
            {filteredProjects.length} project{filteredProjects.length === 1 ? '' : 's'}
          </span>
          <div className={styles.footerActions}>
            <button type="button" className={styles.secondaryButton} onClick={onClose}>
              Cancel
            </button>
            <button
              type="button"
              className={styles.primaryButton}
              disabled={!selectedId}
              onClick={() => handleOpen(selectedId)}
            >
              Open
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
}