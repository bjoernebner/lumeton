import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { pressFirstButton } from '../../.storybook/play';
import { FormIcon } from '../atoms/FormIcon';
import { TypeSymbol } from '../atoms/TypeSymbol';
import { FilterButton } from './FilterButton';

const meta = {
  title: 'Molecules/Lists/FilterButton',
  component: FilterButton,
  parameters: { layout: 'centered' },
  args: { sorts: [], ariaLabel: 'Filter effects', onClear: () => {} },
  decorators: [
    (Story) => (
      <div className="browser-search">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof FilterButton>;
export default meta;
type Story = StoryObj<typeof meta>;

const KINDS = ['dim', 'color', 'motion', 'generic', 'scene'] as const;
const FORMS = ['point', 'line', 'area'] as const;

/** `scene` has no form, so it is disabled while a form is ticked. */
export const Effects: Story = {
  render: function Render(args) {
    const [kinds, setKinds] = useState<string[]>([]);
    const [forms, setForms] = useState<string[]>(['line']);
    const toggle = (list: string[], value: string) =>
      list.includes(value) ? list.filter((item) => item !== value) : [...list, value];
    return (
      <FilterButton
        {...args}
        onClear={() => {
          setKinds([]);
          setForms([]);
        }}
        sorts={[
          {
            label: 'kind',
            entries: KINDS.map((kind) => ({
              value: kind,
              label: kind,
              glyph: <TypeSymbol type={kind} />,
              checked: kinds.includes(kind),
              unavailable: kind === 'scene' && forms.length > 0,
            })),
            onToggle: (value) => setKinds(toggle(kinds, value)),
          },
          {
            label: 'form',
            entries: FORMS.map((form) => ({
              value: form,
              label: form,
              glyph: <FormIcon form={form} />,
              checked: forms.includes(form),
              unavailable: false,
            })),
            onToggle: (value) => setForms(toggle(forms, value)),
          },
        ]}
      />
    );
  },
};

export const Open: Story = { ...Effects, play: pressFirstButton };
