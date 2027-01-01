import { userEvent, within } from 'storybook/test';

/** The canvas of the running story. */
interface Played {
  canvasElement: HTMLElement;
}

/**
 * Focuses the first control with the focus ring. A scripted Tab does not count as keyboard input, so
 * `:focus-visible` stays false; the focus styles also match `[data-focus-visible]` (see styles/base.css).
 */
export async function tabFocus() {
  await userEvent.tab();
  const el = document.activeElement;
  el?.setAttribute('data-focus-visible', '');
  el?.addEventListener('blur', () => el.removeAttribute('data-focus-visible'), { once: true });
}

function firstButton({ canvasElement }: Played): HTMLElement {
  const [button] = within(canvasElement).getAllByRole('button');
  if (!button) throw new Error('The story has no button to play with.');
  return button;
}

/** Opens the menu or list of the first button. */
export async function pressFirstButton(played: Played) {
  await userEvent.click(firstButton(played));
}

/** Opens the context menu of the first element that matches `selector`. */
export async function rightClick(canvasElement: HTMLElement, selector: string) {
  const target = canvasElement.querySelector(selector);
  if (!target) throw new Error(`The story has no ${selector} to right-click.`);
  const { left, top, height } = target.getBoundingClientRect();
  const coords = { clientX: left + 24, clientY: top + height / 2 };
  await userEvent.pointer({ keys: '[MouseRight]', target, coords });
}

/** Shows the tooltip of the first button. */
export async function hoverFirstButton(played: Played) {
  await userEvent.hover(firstButton(played));
  await within(document.body).findByRole('tooltip');
}
