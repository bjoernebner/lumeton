import type { Decorator } from '@storybook/react-vite';
import { ExampleShow, type ExampleState } from './ExampleShow';

/**
 * Wraps a story in the example show. There is no engine: faders and knobs move, all other commands do
 * nothing.
 */
export function inExampleShow(state: ExampleState = {}): Decorator {
  return function InExampleShow(Story) {
    return (
      <ExampleShow state={state}>
        <Story />
      </ExampleShow>
    );
  };
}
