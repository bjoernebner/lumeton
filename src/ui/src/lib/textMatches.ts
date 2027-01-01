/** An empty search matches everything. */
export function textMatches(search: string, ...texts: readonly string[]): boolean {
  const query = search.trim().toLowerCase();
  return query === '' || texts.some((text) => text.toLowerCase().includes(query));
}
