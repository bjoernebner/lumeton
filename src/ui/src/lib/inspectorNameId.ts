/**
 * The id of the name field in the Inspector. It differs from the field of the same object elsewhere, so only
 * one of them opens.
 */
export function inspectorNameId(id: string): string {
  return `inspector/${id}`;
}
