/**
 * The order an 8×8 wall of lights switches on. This is the dither matrix
 * torkiv.com dissolves its pages with, and it is the size of a chessboard, so
 * lights, squares and pieces all appear in the same order.
 */
export const LIGHT_ORDER: readonly number[] = Array.from(
  { length: 64 },
  (_, i) => {
    const x = i % 8;
    const y = i >> 3;
    let v = 0;
    for (let bit = 0; bit < 3; bit += 1) {
      const a = (x >> bit) & 1;
      const b = (y >> bit) & 1;
      v |= ((a ^ b) << (5 - 2 * bit)) | (b << (4 - 2 * bit));
    }
    return v;
  },
);

export function lightOrder(file: number, row: number): number {
  return LIGHT_ORDER[row * 8 + file] ?? 0;
}
