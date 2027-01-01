/** Filters while typing. Escape clears it. */
export function SearchInput({
  value,
  placeholder,
  ariaLabel,
  onChange,
}: {
  value: string;
  placeholder?: string;
  ariaLabel: string;
  onChange: (value: string) => void;
}) {
  return (
    <label className="search-field">
      <svg className="search-field-glyph" width="12" height="12" viewBox="0 0 12 12" aria-hidden>
        <circle cx="5" cy="5" r="3.75" fill="none" stroke="currentColor" strokeWidth="1.5" />
        <path d="M8 8l3 3" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
      </svg>
      <input
        type="search"
        className="search-field-input"
        value={value}
        placeholder={placeholder}
        aria-label={ariaLabel}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Escape' && value) {
            e.stopPropagation();
            onChange('');
          }
        }}
      />
    </label>
  );
}
