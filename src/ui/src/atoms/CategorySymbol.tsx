import type { NodeCategory } from '../protocol/wireTypes';

/**
 * The symbol of a node category on its card. The graph uses no color, so the shape alone tells the categories
 * apart.
 */
export function CategorySymbol({ category }: { category: NodeCategory }) {
  return (
    <svg
      className="category-symbol"
      viewBox="0 0 12 12"
      width="12"
      height="12"
      role="img"
      aria-label={category}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
    >
      <title>{category}</title>
      {category === 'space' ? (
        <>
          <path d="M1 4V1h3M8 1h3v3M11 8v3H8M4 11H1V8" />
          <circle cx="6" cy="6" r="1.6" fill="currentColor" stroke="none" />
        </>
      ) : category === 'wave' ? (
        <path d="M0.8 6C2.2 0.8 3.8 0.8 5.2 6S8.4 11.2 11.2 6" />
      ) : category === 'math' ? (
        <path d="M3 0.8v4.4M0.8 3h4.4M6.8 9h4.4M9.8 1.5l-7.6 9" />
      ) : (
        <g strokeWidth="1.2">
          <circle cx="6" cy="3.9" r="2.7" />
          <circle cx="3.9" cy="7.7" r="2.7" />
          <circle cx="8.1" cy="7.7" r="2.7" />
        </g>
      )}
    </svg>
  );
}
