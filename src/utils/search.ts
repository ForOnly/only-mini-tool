export interface SearchEntry {
  title: string;
  description?: string;
  keywords?: string[];
}

/** 所有词都要命中，允许跨字段、顺序不限。 */
export function searchMatcher(query: string) {
  const words = query.trim().toLowerCase().split(/\s+/);
  return (item: SearchEntry) => {
    const text = [item.title, item.description, ...(item.keywords ?? [])].join("\n").toLowerCase();
    return words.every((word) => text.includes(word));
  };
}
