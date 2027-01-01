import type { NodeValue } from '../lib/valueWidgets';
import { useValueDraft } from './useValueDraft';

/**
 * The hue of each saturation, for its swatch, also while the hue is dragged. A saturation stands right after
 * its hue, among the parameters of a color as among the pins of a node. `hue` is undefined for any other
 * value and for a hue that comes over a wire.
 */
export function useSaturationHues(items: readonly { key: string; hue: number | undefined }[]) {
  const [hues, setDraft] = useValueDraft(items.map(({ hue }) => hue ?? null));
  const place = (key: string) => items.findIndex((item) => item.key === key);
  return {
    hueBefore: (key: string) => hues[place(key) - 1] ?? undefined,
    /** Every edit goes through here. */
    follow: (key: string, value: NodeValue) => {
      const edited = place(key);
      if (typeof hues[edited] !== 'number' || !('percent' in value)) return;
      setDraft(hues.map((hue, index) => (index === edited ? value.percent : hue)));
    },
  };
}
