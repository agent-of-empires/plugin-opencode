// OpenCode 2 TUI part for the AoE companion extension.
//
// OpenCode 2 asks through forms. From 2.4.5 the server part answers them with
// `ctx.session.form.reply` and marks the integration directory, so this relay
// leaves forms to it. Older 2.x builds expose a form API only in the TUI
// context (`context.data.session.form.reply`); there this part watches the AoE
// response file, maps the response labels back onto the form's option values,
// and submits the answer through the TUI API.
//
// OpenCode resolves this file as the plugin's `tui` entrypoint beside
// `index.ts`. Without it, the prompt is published but must be answered in
// OpenCode.

import { unlink } from "node:fs/promises";
import path from "node:path";

import {
  REPLY_NAME,
  REPLY_POLL_MS,
  integrationPaths,
  isRecord,
  processAlive,
  readFormOwner,
  readReply,
  readSnapshot,
  resolveInstanceId,
  runSync,
} from "./index.ts";
import { planFormReply, type Form, type FormReply } from "./forms.ts";

const ID = "aoe.opencode.tui";
const DEBUG = () => process.env.AOE_OPENCODE_DEBUG === "1";

function log(message: string): void {
  if (DEBUG()) console.error(`[aoe-opencode-tui] ${message}`);
}

export type TuiContext = {
  data: {
    session: {
      form: {
        list(sessionID: string): Form[] | undefined;
        sync(sessionID: string, location?: unknown): Promise<void>;
        reply(input: FormReply, location?: unknown): Promise<void>;
      };
    };
  };
};

export type RelayOptions = {
  context: TuiContext;
  instanceId: string;
  directory: string;
  uid?: number;
  pollMs?: number;
  log?: (message: string) => void;
};

export type Relay = {
  pollOnce(): Promise<boolean>;
  start(): void;
  stop(): void;
};

export function createFormRelay(options: RelayOptions): Relay {
  const uid = options.uid ?? process.getuid?.() ?? 0;
  const report = options.log ?? (() => {});
  const attempted = new Set<string>();
  let inFlight = false;
  let timer: ReturnType<typeof setInterval> | undefined;

  const pollOnce = async (): Promise<boolean> => {
    if (inFlight) return false;
    inFlight = true;
    try {
      const snapshot = readSnapshot(options.directory, uid, options.instanceId);
      if (!snapshot || !snapshot.prompt || snapshot.prompt.kind !== "question") return false;
      if (!processAlive(snapshot.writer_pid)) return false;
      // The server part answers forms itself when OpenCode exposes the server
      // form API; only builds without it leave the answer to this relay.
      const owner = readFormOwner(options.directory, uid);
      if (owner?.version === snapshot.provider_version && processAlive(owner.pid)) return false;
      const reply = readReply(options.directory, uid, snapshot);
      // Approval replies belong to the server part; only question answers land here.
      if (!reply || reply.response.kind !== "question") return false;
      if (attempted.has(reply.response_id)) return false;
      const sessionID = snapshot.provider_session_id;
      let forms = options.context.data.session.form.list(sessionID);
      if (forms === undefined) {
        await options.context.data.session.form.sync(sessionID);
        forms = options.context.data.session.form.list(sessionID);
      }
      const form = forms?.find((entry) => entry.id === snapshot.prompt?.id);
      // A form the TUI has not synced yet is retried on the next tick.
      if (!form) return false;
      const plan = planFormReply(snapshot, form, reply.response.answers);
      if (!plan) {
        report(`could not map the reply onto form ${form.id}; answer it in OpenCode`);
        return false;
      }
      try {
        await options.context.data.session.form.reply(plan);
      } catch (error) {
        report(`could not answer form ${form.id}: ${String(error)}`);
        return false;
      }
      attempted.add(reply.response_id);
      try {
        await unlink(path.join(options.directory, REPLY_NAME));
      } catch {
        // The host replaces the file on the next response either way.
      }
      return true;
    } catch (error) {
      report(`could not read the report: ${String(error)}`);
      return false;
    } finally {
      inFlight = false;
    }
  };

  return {
    pollOnce,
    start() {
      if (timer) return;
      timer = setInterval(() => {
        void pollOnce().catch(() => {});
      }, options.pollMs ?? REPLY_POLL_MS);
      timer.unref?.();
    },
    stop() {
      if (timer) clearInterval(timer);
      timer = undefined;
    },
  };
}

async function setup(context: TuiContext): Promise<(() => void) | undefined> {
  const instanceId = resolveInstanceId(process.env, runSync);
  if (!instanceId) return undefined;
  const form = context?.data?.session?.form;
  if (!isRecord(form) || typeof form.list !== "function" || typeof form.reply !== "function") {
    log("this OpenCode build exposes no form API; leaving forms to OpenCode");
    return undefined;
  }
  const uid = process.getuid?.() ?? 0;
  const { dir: directory } = integrationPaths(process.env, uid, instanceId);
  const relay = createFormRelay({ context, instanceId, directory, uid, log });
  log(`watching form prompts in ${directory}`);
  relay.start();
  return () => relay.stop();
}

export default { id: ID, setup };
