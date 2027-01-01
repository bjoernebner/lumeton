import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import {
  LibraryTable,
  LibraryTableBranch,
  LibraryTableGroup,
  LibraryTablePlaceholder,
  LibraryTableRow,
} from './LibraryTable';

const STAGE_COLUMNS = [
  { heading: 'stage', width: '264px' },
  { heading: 'fixtures', width: '110px' },
  { heading: 'universes', width: 'minmax(0, 1fr)' },
];

const STAGES = [
  { id: 'a', name: 'Club Stage', fixtures: '24', universes: '1, 2' },
  { id: 'b', name: 'Pub Stage', fixtures: '8', universes: '1' },
  { id: 'c', name: 'Town Hall', fixtures: '41', universes: '1, 2, 3' },
  { id: 'd', name: 'Town Hall', fixtures: '40', universes: '1, 2, 3' },
];

const USER_MENU = [
  { label: 'Rename', onSelect: () => {} },
  { label: 'Export to File…', onSelect: () => {} },
  { label: 'Delete', deletes: true, onSelect: () => {} },
];

const meta = {
  title: 'Molecules/Lists/LibraryTable',
  component: LibraryTable,
  parameters: { layout: 'padded' },
  args: { columns: STAGE_COLUMNS, label: 'stages', children: null },
  decorators: [
    (Story) => (
      <div style={{ width: 860, background: 'var(--ui-panel)', padding: 16 }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof LibraryTable>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The selected row shows its key. */
export const Stages: Story = {
  render: function Render(args) {
    const [picked, setPicked] = useState('c');
    return (
      <LibraryTable {...args}>
        {STAGES.map((stage, index) => (
          <LibraryTableRow
            key={stage.id}
            name={stage.name}
            nameNumber={index === 3 ? 2 : undefined}
            cells={[
              { content: stage.fixtures, title: stage.fixtures },
              { content: stage.universes, title: stage.universes },
            ]}
            picked={picked === stage.id}
            onPick={() => setPicked(stage.id)}
            rowKey={{ label: 'Import to Show', onClick: () => {} }}
            menuItems={USER_MENU}
          />
        ))}
      </LibraryTable>
    );
  },
};

/** Disabled while the show plays. */
export const KeyInactive: Story = {
  render: (args) => (
    <LibraryTable {...args}>
      <LibraryTableRow
        name="Town Hall"
        cells={[
          { content: '41', title: '41' },
          { content: '1, 2, 3', title: '1, 2, 3' },
        ]}
        picked
        onPick={() => {}}
        rowKey={{
          label: 'Import to Show',
          onClick: () => {},
          disabled: true,
          title: 'Stop playback first',
        }}
        menuItems={USER_MENU}
      />
    </LibraryTable>
  ),
};

/** Effects by type. */
export const Groups: Story = {
  args: { columns: [{ heading: 'effect', width: 'minmax(0, 1fr)' }], showHeadings: false },
  render: (args) => (
    <LibraryTable {...args}>
      <LibraryTableGroup label="dim" />
      <LibraryTableRow
        name="Bounce"
        picked
        onPick={() => {}}
        rowKey={{ label: 'Open in Effect', onClick: () => {} }}
        menuItems={[]}
      />
      <LibraryTableRow name="Breathe" picked={false} onPick={() => {}} menuItems={[]} />
      <LibraryTableGroup label="color" />
      <LibraryTableRow name="Color Chase" picked={false} onPick={() => {}} menuItems={[]} />
    </LibraryTable>
  ),
};

/** Manufacturers, devices and modes. */
export const Levels: Story = {
  args: { columns: [{ heading: 'type', width: 'minmax(0, 1fr)' }], label: 'fixture types' },
  render: function Render(args) {
    const [open, setOpen] = useState(true);
    return (
      <LibraryTable {...args}>
        <LibraryTableBranch name="Robe" open onToggle={() => {}} />
        <LibraryTableBranch
          name="Robin LEDBeam 100"
          depth={1}
          open={open}
          onToggle={() => setOpen((before) => !before)}
        />
        {open ? (
          <LibraryTableRow
            name="14ch  Single 8bit CMY Color"
            depth={2}
            picked
            onPick={() => {}}
            rowKey={{ label: 'Open in Type', onClick: () => {} }}
            menuItems={[{ label: 'Export to File…', onSelect: () => {} }]}
          />
        ) : null}
        <LibraryTableBranch name="Showtec" open={false} onToggle={() => {}} />
      </LibraryTable>
    );
  },
};

/** A file that holds no entry, with the reason in the tooltip. */
export const BrokenFile: Story = {
  render: (args) => (
    <LibraryTable {...args}>
      <LibraryTableRow
        name="Town Hall.lumstage"
        warning="Library file Documents/Lumeton/Library/Stages/Town Hall.lumstage is not valid: not valid JSON: EOF while parsing at line 1 column 1"
        picked={false}
        onPick={() => {}}
        menuItems={[
          { label: 'Show in Folder', onSelect: () => {} },
          { label: 'Delete', deletes: true, onSelect: () => {} },
        ]}
      />
    </LibraryTable>
  ),
};

export const Empty: Story = {
  render: (args) => (
    <LibraryTable {...args}>
      <LibraryTablePlaceholder>No stages yet</LibraryTablePlaceholder>
    </LibraryTable>
  ),
};

export const Renaming: Story = {
  render: (args) => (
    <LibraryTable {...args}>
      <LibraryTableRow
        name="Club Stage"
        cells={[
          { content: '24', title: '24' },
          { content: '1, 2', title: '1, 2' },
        ]}
        picked
        onPick={() => {}}
        menuItems={USER_MENU}
        renaming
        onRename={() => {}}
        onRenameDone={() => {}}
      />
    </LibraryTable>
  ),
};
