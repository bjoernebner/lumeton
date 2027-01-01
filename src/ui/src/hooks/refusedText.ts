import { createContext, useContext } from 'react';

/** Where text fields report a refused text: the Log in the app, the console in Storybook. */
export const RefusedTextContext = createContext<(line: string) => void>((line) =>
  console.warn(line),
);

/** Reports `Clip length "4.x": write bar.beat.quarter, like 4.0.0.` */
export function useRefusedText(): (field: string, typed: string, reason: string) => void {
  const report = useContext(RefusedTextContext);
  return (field, typed, reason) => report(`${field} "${typed}": ${reason}`);
}
