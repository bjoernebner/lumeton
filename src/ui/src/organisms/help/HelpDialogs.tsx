import { useEffect, useState } from 'react';
import { Button } from '../../atoms/Button';
import { everyKeyCommand } from '../../lib/keyCommands';
import { ModalDialog } from '../../molecules/ModalDialog';
import { reportDesktop } from '../../state/reportDesktop';
import { useUiStore } from '../../state/uiStore';

interface ShortcutLine {
  readonly cap: string;
  readonly does: string;
}

/**
 * Reads from the desktop shell once the dialog opens. Null until the answer comes; an error goes to the Log.
 */
function useFromDesktop<T>(read: (api: LumetonDesktop) => Promise<T>, what: string): T | null {
  const [value, setValue] = useState<T | null>(null);
  useEffect(() => {
    const api = window.lumetonDesktop;
    if (!api) return;
    let current = true;
    read(api).then(
      (result) => {
        if (current) setValue(result);
      },
      (error: unknown) => reportDesktop(`Could not read ${what}`, error),
    );
    return () => {
      current = false;
    };
  }, [read, what]);
  return value;
}

const readMenuKeys = (api: LumetonDesktop) => api.menuKeys();
const readAbout = (api: LumetonDesktop) => api.aboutLumeton();

/**
 * The keys of the menus and those of `lib/keyCommands.ts`. Both come from the code that handles them, so the
 * list is always right.
 */
function KeyboardShortcuts() {
  const menuKeys = useFromDesktop(readMenuKeys, 'the keys of the menus');
  const menuLines: ShortcutLine[] = (menuKeys ?? []).map((item) => ({
    cap: item.key,
    does: `${item.menu} › ${item.label}`,
  }));
  // Keys that a menu shows too are listed only there.
  const keyLines = everyKeyCommand().filter(
    (key) => !menuLines.some((line) => line.cap === key.cap),
  );
  return (
    <>
      <ShortcutGroup heading="menus" lines={menuLines} />
      <ShortcutGroup heading="keys" lines={keyLines} />
    </>
  );
}

function ShortcutGroup({ heading, lines }: { heading: string; lines: readonly ShortcutLine[] }) {
  if (lines.length === 0) return null;
  return (
    <section className="help-group" aria-label={heading}>
      <h3 className="help-group-heading">{heading}</h3>
      <dl>
        {lines.map((line) => (
          <div key={`${line.cap}/${line.does}`} className="help-shortcut">
            <dt>
              <kbd className="help-key">{line.cap}</kbd>
            </dt>
            <dd>{line.does}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

/**
 * The version, the license of Lumeton and those of all libraries, as the build has written them (`aboutFile.ts`).
 * The AGPL asks for the lines on copyright, license and warranty, and `NOTICE` makes others keep the author.
 */
function AboutLumeton() {
  const about = useFromDesktop(readAbout, 'the version and the licenses');
  if (!about) return null;
  return (
    <>
      <p className="modal-dialog-text">
        version <span className="mono">{about.version}</span>
      </p>
      <p className="modal-dialog-text">
        © 2027 Björn Ebner. Free software: you may use, share and change it under the AGPL-3.0. It
        comes without any warranty.
      </p>
      <LibraryGroup
        heading="license"
        libraries={[
          {
            name: 'GNU Affero General Public License',
            version: '3',
            license: 'AGPL-3.0-only',
            licenseTexts: about.licenseTexts,
          },
        ]}
      />
      <LibraryGroup heading="engine" libraries={about.engine} />
      <LibraryGroup heading="ui" libraries={about.ui} />
      <LibraryGroup heading="library" libraries={about.library} />
    </>
  );
}

function LibraryGroup({
  heading,
  libraries,
}: {
  heading: string;
  libraries: readonly LumetonThirdPartyLibrary[];
}) {
  return (
    <section className="help-group" aria-label={heading}>
      <h3 className="help-group-heading">{heading}</h3>
      {libraries.map((library) => (
        <details key={`${library.name}@${library.version}`} className="help-library">
          <summary>
            <span className="shortens">{library.name}</span>
            <span className="help-library-version mono">{library.version}</span>
            <span className="help-library-license shortens">{library.license}</span>
          </summary>
          {library.licenseTexts.map((text, index) => (
            <pre key={index} className="help-license-text">
              {text}
            </pre>
          ))}
        </details>
      ))}
    </section>
  );
}

const TITLES = {
  keyboardShortcuts: 'Keyboard Shortcuts',
  about: 'About Lumeton',
} as const;

export function HelpDialogs() {
  const dialog = useUiStore((s) => s.helpDialog);
  const showHelp = useUiStore((s) => s.showHelp);
  if (!dialog) return null;
  const close = () => showHelp(null);
  return (
    <ModalDialog
      title={TITLES[dialog]}
      onClose={close}
      wide
      actions={
        <Button look="text" onClick={close}>
          Close
        </Button>
      }
    >
      {dialog === 'keyboardShortcuts' ? <KeyboardShortcuts /> : <AboutLumeton />}
    </ModalDialog>
  );
}
