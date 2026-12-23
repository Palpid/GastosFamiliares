/**
 * Color constants for categories and members.
 * Uses warm tones from the terracota palette.
 */

// Category colors — 10 distinct warm tones, cycling
const CATEGORY_PALETTE = [
  '#c5613a', // terracota (accent)
  '#b8893a', // amber
  '#7a8c5a', // sage
  '#7a5a8c', // plum
  '#4a8c8c', // teal
  '#b87333', // copper
  '#3a5a7a', // navy
  '#c56a7a', // rose
  '#8c7a5a', // khaki
  '#5a7a6a', // forest
];

export const CATEGORY_COLORS: Record<number, string> = {
  1: CATEGORY_PALETTE[0],
  2: CATEGORY_PALETTE[1],
  3: CATEGORY_PALETTE[2],
  4: CATEGORY_PALETTE[3],
  5: CATEGORY_PALETTE[4],
  6: CATEGORY_PALETTE[5],
  7: CATEGORY_PALETTE[6],
  8: CATEGORY_PALETTE[7],
  9: CATEGORY_PALETTE[8],
  10: CATEGORY_PALETTE[9],
};

// Member colors — 4 distinct warm colors for David, Loli, Ana, Marc
export const MEMBER_COLORS: Record<number, string> = {
  1: '#c5613a', // David — terracota
  2: '#7a8c5a', // Loli — sage
  3: '#7a5a8c', // Ana — plum
  4: '#4a8c8c', // Marc — teal
};

/**
 * Get color for a category, cycling through the palette if unknown ID.
 */
export function getCategoryColor(categoryId: number): string {
  return CATEGORY_COLORS[categoryId] ?? CATEGORY_PALETTE[(categoryId - 1) % CATEGORY_PALETTE.length];
}

/**
 * Get color for a member, cycling through distinct colors if unknown ID.
 */
export function getMemberColor(memberId: number): string {
  const palette = Object.values(MEMBER_COLORS);
  return MEMBER_COLORS[memberId] ?? palette[(memberId - 1) % palette.length];
}

/** Single source of truth for chart colors used by all reports. */
export const CHART_COLORS = CATEGORY_PALETTE;
