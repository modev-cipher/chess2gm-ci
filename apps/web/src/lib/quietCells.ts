/** An area of the screen, in pixels from its top left corner. */
export interface Area {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** No dots this close to a word, then they come back over the next stretch. */
const CLEAR_PX = 10;
const RETURN_PX = 46;

/**
 * How much each dot of the wall may shine, from 0 to 255. Dots are about as
 * thick as a letter's strokes, so any behind a word get tangled up with it.
 */
export function quietCells(
  areas: readonly Area[],
  columns: number,
  rows: number,
  spacing: number,
): Uint8Array<ArrayBuffer> {
  const cells = new Uint8Array(columns * rows).fill(255);
  const reach = CLEAR_PX + RETURN_PX;
  const cellAt = (px: number, last: number) =>
    Math.min(last, Math.max(0, Math.floor(px / spacing)));

  for (const { left, top, right, bottom } of areas) {
    if (bottom < -reach || top > rows * spacing + reach) continue;
    if (right < -reach || left > columns * spacing + reach) continue;
    const lastColumn = cellAt(right + reach, columns - 1);
    const lastRow = cellAt(bottom + reach, rows - 1);
    for (let row = cellAt(top - reach, rows - 1); row <= lastRow; row += 1) {
      const y = (row + 0.5) * spacing;
      const dy = Math.max(top - y, 0, y - bottom);
      for (
        let column = cellAt(left - reach, columns - 1);
        column <= lastColumn;
        column += 1
      ) {
        const x = (column + 0.5) * spacing;
        const dx = Math.max(left - x, 0, x - right);
        const away = (Math.hypot(dx, dy) - CLEAR_PX) / RETURN_PX;
        const t = Math.min(1, Math.max(0, away));
        const shine = Math.round(255 * t * t * (3 - 2 * t));
        const at = row * columns + column;
        if (shine < cells[at]!) cells[at] = shine;
      }
    }
  }
  return cells;
}

/** One step of a dot's fade. Always a whole step, so every dot arrives. */
export function fadeToward(shine: number, goal: number, step: number): number {
  const gap = goal - shine;
  if (gap === 0) return goal;
  const move = Math.max(1, Math.round(Math.abs(gap) * step));
  return shine + Math.sign(gap) * Math.min(Math.abs(gap), move);
}
