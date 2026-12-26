import { visible } from './light';

type Key = [label: string, width: number];

const row = (labels: string, width = 1): Key[] => labels.split(' ').map((l) => [l, width]);

/** The deck of a Lecoo Pro 14, 15 key widths across. */
const ROWS: { height: number; keys: Key[] }[] = [
  { height: 0.62, keys: row('Esc F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12 Del', 15 / 14) },
  { height: 1, keys: [...row('` 1 2 3 4 5 6 7 8 9 0 - ='), ['Backspace', 2]] },
  { height: 1, keys: [['Tab', 1.5], ...row('Q W E R T Y U I O P [ ]'), ['\\', 1.5]] },
  { height: 1, keys: [['Caps', 1.75], ...row("A S D F G H J K L ; '"), ['Enter', 2.25]] },
  { height: 1, keys: [['Shift', 2.25], ...row('Z X C V B N M , . /'), ['Shift', 2.75]] },
  {
    height: 1,
    keys: [['Ctrl', 1.25], ...row('Fn ⊞ Alt'), ['', 5.75], ...row('Alt ≡ ← ↕ →')],
  },
];

const UNIT = 40;
const GAP = 4;
const PAD = 14;
const TOP = 40;

interface Placed {
  id: string;
  label: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

const KEYS: Placed[] = [];
let bottom = TOP;
ROWS.forEach((r, ri) => {
  let x = PAD;
  r.keys.forEach(([label, width], ki) => {
    KEYS.push({ id: `${ri}-${ki}`, label, x, y: bottom, w: width * UNIT - GAP, h: r.height * UNIT - GAP });
    x += width * UNIT;
  });
  bottom += r.height * UNIT;
});
const WIDTH = 15 * UNIT - GAP + 2 * PAD;
const HEIGHT = bottom - GAP + PAD;

function Legends({ fill }: { fill: string }) {
  return (
    <g fill={fill} fontSize={11} fontWeight={600} textAnchor="middle">
      {KEYS.map((k) => (
        <text key={k.id} x={k.x + k.w / 2} y={k.y + k.h / 2 + 4}>
          {k.label}
        </text>
      ))}
    </g>
  );
}

/** `duty` is 0..1. Only the opacity of one layer changes with it. */
export function KeyboardDeck({ duty, label }: { duty: number; label: string }) {
  return (
    <svg
      viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
      className="block w-full max-w-[660px] mx-auto"
      role="img"
      aria-label={label}
    >
      <rect width={WIDTH} height={HEIGHT} rx={10} fill="var(--color-chassis)" />
      <circle
        cx={WIDTH / 2}
        cy={TOP / 2 + 1}
        r={10}
        fill="none"
        stroke="var(--color-glow)"
        strokeOpacity={0.35}
        strokeWidth={2}
      />
      {KEYS.map((k) => (
        <rect key={k.id} x={k.x} y={k.y} width={k.w} height={k.h} rx={4} fill="var(--color-key)" />
      ))}
      <Legends fill="#6f737c" />
      <g style={{ opacity: visible(duty) }}>
        <Legends fill="var(--color-glow)" />
      </g>
    </svg>
  );
}
