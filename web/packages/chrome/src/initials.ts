const graphemes = new Intl.Segmenter(undefined, { granularity: "grapheme" });

function firstCharacter(word: string): string {
  const first = graphemes.segment(word)[Symbol.iterator]().next();
  return first.done ? "" : first.value.segment.toLocaleUpperCase();
}

/**
 * The avatar's letters (components.md, AccountSlot). With a person's name: the first character
 * of the first word and of the last word ("Mario Ferreira" → "MF", "Dee" → "D"). With only a
 * login: its first character ("ops-bot" → "O"), never split on - . _, since a login's parts
 * aren't names. Whole characters (graphemes), so accented and non-Latin names keep theirs.
 */
export function initials(name: string | undefined, login: string): string {
  const words = (name ?? "").trim().split(/\s+/u).filter(Boolean);
  const [first, ...rest] = words;
  if (first === undefined) return firstCharacter(login.trim());
  const last = rest.at(-1);
  return firstCharacter(first) + (last === undefined ? "" : firstCharacter(last));
}
