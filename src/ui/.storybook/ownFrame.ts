/**
 * Gives every story on the Docs page its own frame of this height, for menus and dialogs that cover the
 * window, and for organisms, which share global stores.
 */
export const ownFrame = (height: number) => ({
  docs: { story: { inline: false, height: `${height}px` } },
});
