interface Props {
  checked: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
  label: string;
}

export function Toggle({ checked, onChange, disabled, label }: Props) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      onClick={() => onChange(!checked)}
      disabled={disabled}
      className={
        // The padding of ::before brings the target up to 40x32
        'relative shrink-0 h-5 w-10 rounded-full border transition-colors duration-150 disabled:opacity-50 ' +
        'before:absolute before:-inset-x-px before:-inset-y-[7px] ' +
        (checked ? 'bg-accent border-accent' : 'bg-card border-ctl enabled:hover:bg-hover')
      }
    >
      <span
        aria-hidden
        className={
          'absolute top-1/2 -translate-y-1/2 rounded-full transition-[left] duration-150 ' +
          (checked ? 'h-3.5 w-3.5 left-[21px] bg-on-accent' : 'h-3 w-3 left-[3px] bg-ctl')
        }
      />
    </button>
  );
}
