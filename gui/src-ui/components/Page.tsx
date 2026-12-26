import type { ReactNode } from 'react';

interface Props {
  title: string;
  /** One line under the title, only where it adds something. */
  note?: string;
  action?: ReactNode;
  children: ReactNode;
}

export function Page({ title, note, action, children }: Props) {
  return (
    <div className="flex flex-col gap-4">
      <header className="flex items-center justify-between gap-4 min-h-8">
        <div>
          <h1 className="text-2xl font-semibold text-strong tracking-tight">{title}</h1>
          {note ? <p className="text-xs text-mute mt-0.5">{note}</p> : null}
        </div>
        {action}
      </header>
      {children}
    </div>
  );
}

/** Error of the last action, announced to screen readers. */
export function ErrorLine({ children }: { children: string | null }) {
  return children ? (
    <p role="alert" className="text-sm text-err mt-3">
      {children}
    </p>
  ) : null;
}
