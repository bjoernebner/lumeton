/**
 * The text in the middle of an empty panel: what is missing and, if needed, how to add it. The panel stays a
 * drop target.
 */
export function EmptyState({ children }: { children: string }) {
  return <p className="empty-state">{children}</p>;
}
