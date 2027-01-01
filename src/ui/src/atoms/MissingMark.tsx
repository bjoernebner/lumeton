/** Says that an effect gives no light because something is missing. */
export function MissingMark({ title }: { title?: string }) {
  return (
    <span className="missing-mark" title={title}>
      missing
    </span>
  );
}
