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

export {
  submitCommands,
  onSimEvents,
  setVisibleScopes,
  getSubscriptions,
};
