import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  PROTOCOL_VERSION,
  type Command,
  type CommandBatch,
  type EventBatch,
  type Scope,
  type SubscriptionSnapshot,
} from "@/types/protocol";
import type { LoadedProject, ProjectView } from "@/types/project";
import type { ChipDefId } from "@/types/protocol";
import type { ChipViewDef } from "@/types/view";
import type { ImportedChip } from "@/types/chip";

const EVENT_CHANNEL = "sim://events";

let nextBatchId = 1;
let nextSeq = 0;

const submitCommands = async (cmds: Command[]): Promise<EventBatch> => {
  const batch: CommandBatch = {
    v: PROTOCOL_VERSION,
    batchId: nextBatchId++,
    seqStart: nextSeq,
    cmds,
  };
  nextSeq += cmds.length;
  return invoke<EventBatch>("submit_commands", { batch });
};

const onSimEvents = (
  handler: (batch: EventBatch) => void,
): Promise<UnlistenFn> => {
  return listen<EventBatch>(EVENT_CHANNEL, (event) => handler(event.payload));
};

const setVisibleScopes = async (scopes: Scope[]): Promise<void> => {
  await invoke("set_visible_scopes", { scopes });
};

const getSubscriptions = (): Promise<SubscriptionSnapshot> => {
  return invoke<SubscriptionSnapshot>("get_subscriptions");
};

const saveProject = (projectId: string, view: ProjectView): Promise<void> => {
  return invoke("save_project", { projectId, view });
};

const loadProject = (
  projectId: string,
): Promise<LoadedProject | null> => {
  return invoke<LoadedProject | null>("load_project", { projectId });
};

const exportChip = (
  defId: ChipDefId,
  views: ChipViewDef[],
  path: string,
): Promise<void> => {
  return invoke("export_chip", { defId, views, path });
};

const importChip = (path: string): Promise<ImportedChip> => {
  return invoke<ImportedChip>("import_chip", { path });
};

export {
  submitCommands,
  onSimEvents,
  setVisibleScopes,
  getSubscriptions,
  saveProject,
  loadProject,
  exportChip,
  importChip,
};
