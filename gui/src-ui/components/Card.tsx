import type { ReactNode } from 'react';

interface Props {
  title?: ReactNode;
  action?: ReactNode;
  children: ReactNode;
  className?: string;
}

export function Card({ title, action, children, className }: Props) {
  return (
    <section className={'bg-card border border-line rounded-lg p-4 ' + (className ?? '')}>
      {title !== undefined || action !== undefined ? (
        <header className="flex items-center justify-between gap-4 min-h-6 mb-3">
          {title !== undefined ? (
            <h2 className="text-sm font-semibold text-strong">{title}</h2>
          ) : (
            <span />
          )}
          {action}
        </header>
      ) : null}
      {children}
    </section>
  );
}
