import type { ButtonHTMLAttributes } from 'react';

interface Props extends ButtonHTMLAttributes<HTMLButtonElement> {
  primary?: boolean;
}

export function Button({ primary, className, ...rest }: Props) {
  return (
    <button
      type="button"
      {...rest}
      className={
        'h-8 px-3 rounded text-sm font-semibold whitespace-nowrap transition-colors duration-100 disabled:opacity-50 ' +
        (primary
          ? 'bg-accent text-on-accent enabled:hover:bg-accent-hover enabled:active:bg-accent-press '
          : 'border border-ctl text-text enabled:hover:bg-hover enabled:active:bg-sel ') +
        (className ?? '')
      }
    />
  );
}
