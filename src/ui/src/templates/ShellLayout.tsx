import type { ReactNode } from 'react';

/**
 * The layout of the app: transport on top, Browser, workspace with the field below it, Inspector, and the
 * status bar. The page fills the areas; an area without content is left out.
 */
export function ShellLayout({
  transport,
  browser,
  workspace,
  field,
  inspector,
  statusBar,
}: {
  transport: ReactNode;
  browser: ReactNode;
  workspace: ReactNode;
  field: ReactNode;
  inspector: ReactNode;
  statusBar: ReactNode;
}) {
  return (
    <div className="shell">
      {transport}
      <div className="shell-body">
        {browser}
        <div className="shell-column">
          {workspace}
          {field}
        </div>
        {inspector}
      </div>
      {statusBar}
    </div>
  );
}
