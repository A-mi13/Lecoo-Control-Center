import type { ReactNode } from 'react';

interface Props {
  selected: boolean;
  onSelect: () => void;
  icon?: ReactNode;
  title: string;
  note?: string;
  className?: string;
}

/** A radio button the size of a card. Put them in a role="radiogroup". */
export function ChoiceCard({ selected, onSelect, icon, title, note, className }: Props) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      onClick={onSelect}
      className={
        'relative text-left rounded-lg border p-4 transition-colors duration-100 ' +
        (selected
          ? 'bg-sel border-accent ring-1 ring-accent '
          : 'bg-card border-line hover:border-ctl hover:bg-hover ') +
        (className ?? '')
      }
    >
      {icon}
      <span className="block text-sm font-semibold text-strong">{title}</span>
      {note ? <span className="block text-xs text-mute mt-0.5">{note}</span> : null}
      {selected ? <Check className="absolute top-3 right-3 text-accent" /> : null}
    </button>
  );
}

export function Check({ className }: { className?: string }) {
  return (
    <svg
      aria-hidden
      viewBox="0 0 16 16"
      width={16}
      height={16}
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
    >
      <path d="M3 8.5 6.5 12 13 4.5" />
    </svg>
  );
}
