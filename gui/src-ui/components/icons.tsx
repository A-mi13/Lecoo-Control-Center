interface IconProps {
  className?: string;
}

const common = {
  fill: 'none',
  stroke: 'currentColor',
  strokeWidth: 1.6,
  strokeLinecap: 'round' as const,
  strokeLinejoin: 'round' as const,
  viewBox: '0 0 24 24',
  'aria-hidden': true,
};

export function FanIcon({ className }: IconProps) {
  return (
    <svg {...common} className={className}>
      <circle cx="12" cy="12" r="2" />
      <path d="M12 10c0-3 0-7 3-7s3 4 0 7" />
      <path d="M14 12c3 0 7 0 7 3s-4 3-7 0" />
      <path d="M12 14c0 3 0 7-3 7s-3-4 0-7" />
      <path d="M10 12c-3 0-7 0-7-3s4-3 7 0" />
    </svg>
  );
}

export function MoonIcon({ className }: IconProps) {
  return (
    <svg {...common} className={className}>
      <path d="M20 14.5A8.5 8.5 0 0 1 9.5 4 8.5 8.5 0 1 0 20 14.5Z" />
    </svg>
  );
}

export function GaugeIcon({ className }: IconProps) {
  return (
    <svg {...common} className={className}>
      <path d="M4.5 18a9 9 0 1 1 15 0" />
      <path d="M12 13V8" />
      <circle cx="12" cy="14" r="1.2" />
    </svg>
  );
}

export function BoltIcon({ className }: IconProps) {
  return (
    <svg {...common} className={className}>
      <path d="M13 3 5 13.5h6L10 21l8-10.5h-6L13 3Z" />
    </svg>
  );
}
