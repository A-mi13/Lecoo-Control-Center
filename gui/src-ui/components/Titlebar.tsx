import { useTranslation } from 'react-i18next';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { useConnectionStatus, type ConnectionStatus } from '@/hooks/useConnectionStatus';

export function Titlebar() {
  const { t } = useTranslation();
  const status = useConnectionStatus();

  const w = getCurrentWindow();

  return (
    <div
      data-tauri-drag-region
      className="h-9 shrink-0 bg-side border-b border-line flex items-stretch select-none"
    >
      <div
        data-tauri-drag-region
        className="flex-1 flex items-center px-3 gap-3 min-w-0"
      >
        <span data-tauri-drag-region className="text-xs text-mute shrink-0">
          {t('app.name')}
        </span>
        <div className="flex-1" />
        <ConnectionPill status={status} t={t} />
      </div>

      <div className="flex items-stretch shrink-0">
        <WinButton onClick={() => w.minimize()} title={t('window.minimize')}>
          <MinIcon />
        </WinButton>
        <WinButton onClick={() => w.toggleMaximize()} title={t('window.maximize')}>
          <MaxIcon />
        </WinButton>
        <WinButton onClick={() => w.close()} title={t('window.close')} danger>
          <CloseIcon />
        </WinButton>
      </div>
    </div>
  );
}

function WinButton({
  children,
  onClick,
  title,
  danger,
}: {
  children: React.ReactNode;
  onClick: () => void;
  title: string;
  danger?: boolean;
}) {
  return (
    <button
      type="button"
      title={title}
      aria-label={title}
      onClick={onClick}
      className={
        'w-11 flex items-center justify-center text-text transition-colors duration-100 ' +
        (danger
          ? 'hover:bg-[#e81123] hover:text-white'
          : 'hover:bg-hover hover:text-strong')
      }
    >
      {children}
    </button>
  );
}

function MinIcon() {
  return (
    <svg
      width={10}
      height={10}
      viewBox="0 0 10 10"
      fill="none"
      stroke="currentColor"
      strokeWidth={1}
      aria-hidden
    >
      <line x1={1} y1={5.5} x2={9} y2={5.5} />
    </svg>
  );
}

function MaxIcon() {
  return (
    <svg
      width={10}
      height={10}
      viewBox="0 0 10 10"
      fill="none"
      stroke="currentColor"
      strokeWidth={1}
      aria-hidden
    >
      <rect x={1} y={1} width={8} height={8} />
    </svg>
  );
}

function CloseIcon() {
  return (
    <svg
      width={10}
      height={10}
      viewBox="0 0 10 10"
      fill="none"
      stroke="currentColor"
      strokeWidth={1}
      strokeLinecap="square"
      aria-hidden
    >
      <line x1={1} y1={1} x2={9} y2={9} />
      <line x1={9} y1={1} x2={1} y2={9} />
    </svg>
  );
}

function ConnectionPill({
  status,
  t,
}: {
  status: ConnectionStatus;
  t: (key: string) => string;
}) {
  const { color, label } = (() => {
    switch (status.kind) {
      case 'connected':
        return { color: 'var(--color-ok)', label: t('connection.connected') };
      case 'connecting':
        return { color: 'var(--color-warn)', label: t('connection.connecting') };
      case 'unsupported':
        return { color: 'var(--color-warn)', label: t('connection.unsupported') };
      case 'error':
        return { color: 'var(--color-err)', label: t('connection.error') };
      case 'disconnected':
      default:
        return { color: 'var(--color-mute)', label: t('connection.disconnected') };
    }
  })();

  return (
    <div className="flex items-center gap-1.5 text-xs text-mute shrink-0">
      <span
        className="lc-dot w-2 h-2 rounded-full"
        style={{ backgroundColor: color }}
      />
      <span>{label}</span>
    </div>
  );
}
