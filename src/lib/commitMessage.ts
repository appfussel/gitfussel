export const COMMIT_ACTIONS = ["INIT", "ADD", "UPDATE", "DELETE", "FIX", "REFACTOR", "MOVE", "RENAME", "MERGE", "DOCS", "TEST", "CHORE"] as const;

export type CommitAction = (typeof COMMIT_ACTIONS)[number];

export const DEFAULT_ACTION: CommitAction = "ADD";

export function isCommitAction(value: unknown): value is CommitAction {
  return (COMMIT_ACTIONS as readonly unknown[]).includes(value);
}

export type CommitParts = { action: string; subject: string; description: string; ticket: string };

/**
 * `ACTION: subject`, a blank line and the description, then a blank line and `RE: ticket`
 * when a ticket is given.
 */
export function composeMessage({ action, subject, description, ticket }: CommitParts): string {
  const title = subject.trim();
  const parts = [action ? `${action}: ${title}` : title];
  if (description.trim()) parts.push(description.trim());
  if (ticket.trim()) parts.push(`RE: ${ticket.trim()}`);
  return parts.join("\n\n");
}

/** Splits a message written by `composeMessage` back into its parts (for amend and history). */
export function parseMessage(message: string): CommitParts {
  const lines = message.trim().split("\n");
  let title = lines[0] ?? "";
  let action = "";
  const match = /^([A-Z]+):\s*(.*)$/.exec(title);
  if (match && isCommitAction(match[1])) {
    action = match[1];
    title = match[2];
  }
  let rest = lines.slice(1).join("\n").trim();
  let ticket = "";
  const re = /(?:^|\n\n)RE: (.+)$/.exec(rest);
  if (re) {
    ticket = re[1].trim();
    rest = rest.slice(0, re.index).trim();
  }
  return { action, subject: title, description: rest, ticket };
}
