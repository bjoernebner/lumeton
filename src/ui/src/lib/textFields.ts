/** Turns line breaks into spaces. */
export function oneLine(raw: string): string {
  return raw.replace(/[\r\n]+/g, ' ');
}

/** Null for a valid name. */
export function nameError(name: string): string | null {
  return name.trim() ? null : 'a name is never empty.';
}
