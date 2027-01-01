/** In lowercase. */
export function searchWords(search: string): readonly string[] {
  return search
    .toLowerCase()
    .split(/\s+/)
    .filter((word) => word !== '');
}

/** `inside` when at least one word is not at the start of a word. */
export type WordsMatch = 'atWordStart' | 'inside';

const LETTER_OR_DIGIT = /[\p{L}\p{N}]/u;

function startsAWord(text: string, word: string): boolean {
  for (let at = text.indexOf(word); at >= 0; at = text.indexOf(word, at + 1)) {
    if (at === 0 || !LETTER_OR_DIGIT.test(text.charAt(at - 1))) return true;
  }
  return false;
}

/** In any order. Null when one word is missing. `text` must be lowercase. */
export function matchWords(words: readonly string[], text: string): WordsMatch | null {
  if (!words.every((word) => text.includes(word))) return null;
  return words.every((word) => startsAWord(text, word)) ? 'atWordStart' : 'inside';
}
