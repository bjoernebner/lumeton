import { TypeSymbol } from '../../atoms/TypeSymbol';
import { cx } from '../../lib/cx';
import { siblingNumbers } from '../../lib/siblingNames';
import { BrowserRow } from '../../molecules/BrowserRow';
import { TreeNode } from '../../molecules/TreeNode';
import type { FixturePart } from '../../protocol/wireTypes';
import {
  capabilitiesOfPart,
  showsCapabilities,
  type CapabilityOfFixture,
} from '../../show/fixtureDisplay';
import { capabilityText, heldBy, type PartTree } from '../../show/fixtureParts';
import { pickedCapability, pickedPart } from '../../show/lampPick';
import { fxChainItem, startInstanceDrag } from '../fx-chain/showInFxChain';
import type { FixtureListScope, OpenGroupFill, TypedFixtureRow } from './fixtureListRows';
import type { RowPicking } from './listPick';
import { useRowFold } from './rowFold';

/** The capabilities and parts of a fixture. Parts without a listed capability are left out. */
export function PartRows({
  scope,
  row,
  part,
  picking,
}: {
  scope: FixtureListScope;
  row: TypedFixtureRow;
  part: PartTree;
  picking: RowPicking;
}) {
  const listed = scope.fill?.fitting ?? null;
  const capabilities = capabilitiesOfPart(row, part, listed);
  const parts = part.parts.filter((child) => showsCapabilities(row, child, listed));
  const partNumbers = siblingNumbers(part.parts);
  return (
    <>
      {capabilities.length > 0 ? (
        <ul className="tree-list tree-list--nested">
          {capabilities.map((item) => (
            <li key={item.instance.id}>
              <CapabilityRow scope={scope} row={row} item={item} picking={picking} />
            </li>
          ))}
        </ul>
      ) : null}
      {parts.length > 0 ? (
        <ul className="tree-list tree-list--nested">
          {parts.map((child) => (
            <PartRow
              key={child.id}
              scope={scope}
              row={row}
              part={child}
              number={partNumbers.get(child.id)}
              picking={picking}
            />
          ))}
        </ul>
      ) : null}
    </>
  );
}

function PartRow({
  scope,
  row,
  part,
  number,
  picking,
}: {
  scope: FixtureListScope;
  row: TypedFixtureRow;
  part: FixturePart;
  number: number | undefined;
  picking: RowPicking;
}) {
  const picked = pickedPart(row.fixture.id, part.id);
  const { open, toggle } = useRowFold(scope.tree, picked, true);
  return (
    <TreeNode
      expanded={open}
      onToggle={toggle}
      toggleLabel="part"
      row={
        <BrowserRow
          selected={picking.isPicked(picked)}
          label={part.name}
          labelNumber={number}
          title="Fixture part (from type)"
          onSelect={scope.use === 'read' ? undefined : (keys) => picking.click(picked, keys)}
          // A right-click must not pick the part up.
          rightClickSelects={false}
          menuItems={() => picking.menuItems(picked)}
          onCarryStart={scope.use === 'fill' ? (e) => picking.press(e, picked) : undefined}
        />
      }
    >
      <PartRows scope={scope} row={row} part={part} picking={picking} />
    </TreeNode>
  );
}

/**
 * A capability. In `monitor` it can be dragged into the FX Chain. In `assign` a click grabs it instead of
 * selecting it, because a selection would replace the group in the Inspector.
 */
function CapabilityRow({
  scope,
  row,
  item,
  picking,
}: {
  scope: FixtureListScope;
  row: TypedFixtureRow;
  item: CapabilityOfFixture;
  picking: RowPicking;
}) {
  const { use, fill } = scope;
  const { fixture, fixtureType } = row;
  const { instance, capability } = item;
  const picked = pickedCapability(fixture.id, instance.id);
  return (
    <BrowserRow
      selected={picking.isPicked(picked)}
      leading={<CapabilityIcon item={item} fill={fill} />}
      label={capabilityText(fixtureType, capability)}
      title="Fixture capability"
      onSelect={use === 'read' ? undefined : (keys) => picking.click(picked, keys)}
      // As on a fixture, a right-click grabs nothing.
      rightClickSelects={use !== 'fill'}
      menuItems={() => [
        ...(use === 'build' || use === 'fill' ? [fxChainItem(fixture.id, instance.id)] : []),
        ...picking.menuItems(picked).map((item) => ({ ...item, startsPart: true })),
      ]}
      draggable={use === 'explain'}
      onDragStart={(e) => startInstanceDrag(e, instance.id)}
      onCarryStart={use === 'fill' ? (e) => picking.press(e, picked) : undefined}
    />
  );
}

/** In `assign` it has the color of the group if the group holds it. */
function CapabilityIcon({ item, fill }: { item: CapabilityOfFixture; fill: OpenGroupFill | null }) {
  const symbol = <TypeSymbol type={heldBy(item.capability)} />;
  if (!fill) return symbol;
  return (
    <span
      className={cx('capability-fill', fill.held.has(item.instance.id) ? 'is-held' : 'is-fitting')}
      style={{ ['--group-color' as string]: fill.color }}
    >
      {symbol}
    </span>
  );
}
