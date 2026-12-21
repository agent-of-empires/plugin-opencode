// Shared OpenCode 2 form mapping for the server part and the TUI relay.
//
// AoE publishes option labels as question choices. OpenCode's form reply takes
// field values, so both reply paths map the selected labels back onto the
// form's option values before submitting.

import type { Answer, Snapshot } from "./index.ts";

export type FormOption = { value: string; label: string };

export type FormField = {
  key: string;
  type: "string" | "number" | "integer" | "boolean" | "multiselect" | "external";
  title?: string;
  required?: boolean;
  hidden?: boolean;
  when?: { key: string; op: "eq" | "neq"; value: string | number | boolean }[];
  options?: FormOption[];
  custom?: boolean;
};

export type Form = { id: string; sessionID: string; fields: FormField[] };

export type FormReply = {
  sessionID: string;
  formID: string;
  answer: Record<string, string | number | boolean | string[]>;
};

function sameScalar(left: unknown, right: unknown): boolean {
  if (typeof left === "object" || typeof right === "object") return false;
  return String(left) === String(right);
}

/// A conditional field applies when every `when` clause holds for the answers
/// collected so far. Unanswered keys leave the field included rather than
/// guessed away.
export function applies(field: FormField, answers: Record<string, unknown>): boolean {
  for (const condition of field.when ?? []) {
    if (!(condition.key in answers)) continue;
    const equal = sameScalar(answers[condition.key], condition.value);
    if (condition.op === "eq" ? !equal : equal) return false;
  }
  return true;
}

/// Translate one AoE answer into the value the form field declares. Option
/// labels stand for their values, and a custom answer becomes the typed value.
function answerValue(answer: Answer, field: FormField): FormReply["answer"][string] | undefined {
  const selected = answer.selected_options;
  const custom = answer.custom_input?.trim();
  const options = field.options ?? [];
  switch (field.type) {
    case "multiselect": {
      const values: string[] = [];
      for (const label of selected) {
        const option = options.find((entry) => entry.label === label);
        if (!option) return undefined;
        values.push(option.value);
      }
      if (custom) values.push(custom);
      return values;
    }
    case "boolean": {
      const word = (custom ?? selected[0] ?? "").trim().toLowerCase();
      if (["true", "yes", "1", "on"].includes(word)) return true;
      if (["false", "no", "0", "off"].includes(word)) return false;
      return undefined;
    }
    case "number":
    case "integer": {
      const raw = custom ?? selected[0];
      if (raw === undefined) return undefined;
      const value = Number(raw);
      if (!Number.isFinite(value)) return undefined;
      return field.type === "integer" ? Math.trunc(value) : value;
    }
    default: {
      if (selected.length === 1) {
        const option = options.find((entry) => entry.label === selected[0]);
        if (option) return option.value;
        return selected[0];
      }
      if (custom) return custom;
      return undefined;
    }
  }
}

/// Build the form reply for the prompt a snapshot publishes. A form that
/// cannot be mapped completely is left to OpenCode instead of submitting a
/// partial answer.
export function planFormReply(snapshot: Snapshot, form: Form, answers: Answer[]): FormReply | undefined {
  const prompt = snapshot.prompt;
  if (!prompt || prompt.kind !== "question") return undefined;
  if (form.sessionID !== snapshot.provider_session_id || prompt.id !== form.id) return undefined;
  const values: FormReply["answer"] = {};
  for (const field of form.fields) {
    if (field.hidden || field.type === "external") continue;
    if (!applies(field, values)) continue;
    const answer = answers.find((entry) => entry.id === field.key);
    if (!answer) {
      if (field.required) return undefined;
      continue;
    }
    const value = answerValue(answer, field);
    if (value === undefined) {
      if (field.required) return undefined;
      continue;
    }
    values[field.key] = value;
  }
  return { sessionID: form.sessionID, formID: form.id, answer: values };
}
