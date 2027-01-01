/** The file name without `.lum`. */
export function documentTitle(path: string | null | undefined): string {
  if (!path) return 'Untitled';
  const base = path.split(/[/\\]/).pop() ?? path;
  return base.replace(/\.lum$/i, '') || 'Untitled';
}
